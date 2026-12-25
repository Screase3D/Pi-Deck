//! The programs beyond our catalogue: which there are, what they take, which
//! of them a handheld hardly needs, and which have to stay.
//!
//! Everything here only reads and decides. apt says what would go, the daemon
//! carries it out.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// More at once is a mistake.
const MOST: usize = 80;

/// Programs that came or went together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    /// What the user has picked, see [`Pick`].
    pub ids: Vec<String>,
    /// Their names at that time.
    pub names: Vec<String>,
    pub installed: bool,
    /// Every package that goes along.
    #[serde(default)]
    pub packages: Vec<String>,
    /// Those of them which were only there because of others.
    #[serde(default)]
    pub auto: Vec<String>,
    /// Packages that stay although the list that wanted them goes.
    #[serde(default)]
    pub kept: Vec<String>,
}

/// One thing that can be removed: `apt:name`, `flatpak:id` or `group:id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick<'a> {
    Package(&'a str),
    Flatpak(&'a str),
    Group(&'static Group),
}

impl<'a> Pick<'a> {
    pub fn parse(id: &'a str) -> Result<Self> {
        let unknown = || Error::invalid(format!("not a program: {id}"));
        let (kind, name) = id.split_once(':').ok_or_else(unknown)?;
        match kind {
            "apt" if package_name(name) => Ok(Self::Package(name)),
            "flatpak" if flatpak_id(name) => Ok(Self::Flatpak(name)),
            "group" => GROUPS
                .iter()
                .find(|g| g.id == name)
                .map(Self::Group)
                .ok_or_else(unknown),
            _ => Err(unknown()),
        }
    }
}

pub fn check_picks(ids: &[String]) -> Result<()> {
    if ids.is_empty() || ids.len() > MOST {
        return Err(Error::invalid(format!("pick 1 to {MOST} programs")));
    }
    ids.iter().try_for_each(|id| Pick::parse(id).map(|_| ()))
}

/// One program somebody wants to have. Groups only exist to be removed.
pub fn check_wish(id: &str) -> Result<()> {
    match Pick::parse(id)? {
        // For apt this would mean to remove it.
        Pick::Package(name) if name.ends_with('-') => {
            Err(Error::invalid(format!("not a package: {name}")))
        }
        Pick::Package(_) | Pick::Flatpak(_) => Ok(()),
        Pick::Group(group) => Err(Error::invalid(format!("not a program: {}", group.id))),
    }
}

/// The rules of Debian for names. Nothing else reaches the command line.
pub fn package_name(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    (2..128).contains(&name.len())
        && name.starts_with(plain)
        && name.chars().all(|c| plain(c) || "+-.".contains(c))
}

fn flatpak_id(id: &str) -> bool {
    id.len() < 256
        && id.split('.').count() >= 3
        && id.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
        })
}

// ---------------------------------------------------------------- packages

/// An installed package, from `/var/lib/dpkg/status`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub kilobytes: u64,
    /// The system does not run without it, in the words of Debian.
    pub vital: bool,
    /// Only a list of other packages.
    pub list: bool,
    /// Nothing anybody would start.
    pub library: bool,
    pub summary: String,
    /// What it wants to have around, without versions.
    pub wants: Vec<String>,
    /// What it does not work without, each with the alternatives.
    pub needs: Vec<Vec<String>>,
}

/// `foo (>= 1.2)` or `foo:any` without the rest.
fn bare(dependency: &str) -> Option<String> {
    let name = dependency.trim().split([' ', ':', '(']).next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// Fields that continue on the next line are only read as far as needed.
pub fn read_packages(status: &str) -> Vec<Package> {
    status
        .split("\n\n")
        .filter_map(|part| {
            let fields: HashMap<&str, &str> = part
                .lines()
                .filter(|l| !l.starts_with(' '))
                .filter_map(|l| l.split_once(": "))
                .collect();
            let get = |key: &str| fields.get(key).copied().unwrap_or_default();
            if get("Status") != "install ok installed" {
                return None;
            }
            let name = get("Package").to_owned();
            let summary = get("Description").to_owned();
            let section = get("Section").rsplit('/').next().unwrap_or_default();
            let kilobytes = get("Installed-Size").parse().unwrap_or(0);
            Some(Package {
                vital: ["Essential", "Protected", "Important"]
                    .iter()
                    .any(|key| get(key) == "yes")
                    || ["required", "important"].contains(&get("Priority")),
                list: ["metapackages", "tasks"].contains(&section)
                    || name.starts_with("task-")
                    || kilobytes <= 100 && is_list(&summary),
                wants: ["Pre-Depends", "Depends", "Recommends"]
                    .iter()
                    .flat_map(|key| get(key).split([',', '|']))
                    .filter_map(bare)
                    .collect(),
                needs: ["Pre-Depends", "Depends"]
                    .iter()
                    .flat_map(|key| get(key).split(','))
                    .map(|one| one.split('|').filter_map(bare).collect::<Vec<_>>())
                    .filter(|one| !one.is_empty())
                    .collect(),
                library: ["libs", "oldlibs", "libdevel", "introspection", "fonts"]
                    .contains(&section),
                name,
                kilobytes,
                summary,
            })
        })
        .collect()
}

fn is_list(summary: &str) -> bool {
    let summary = summary.to_lowercase();
    ["metapackage", "meta-package", "meta package"]
        .iter()
        .any(|word| summary.contains(word))
}

/// Names of what was only installed because of something else, from
/// `/var/lib/apt/extended_states`.
pub fn read_auto(states: &str) -> HashSet<String> {
    states
        .split("\n\n")
        .filter(|part| part.lines().any(|l| l == "Auto-Installed: 1"))
        .filter_map(|part| part.lines().find_map(|l| l.strip_prefix("Package: ")))
        .map(str::to_owned)
        .collect()
}

/// The same file, but as if somebody had asked for these packages.
pub fn mark_wanted(states: &str, names: &[String]) -> String {
    states
        .split("\n\n")
        .filter(|part| {
            !part
                .lines()
                .find_map(|l| l.strip_prefix("Package: "))
                .is_some_and(|name| names.iter().any(|n| n == name))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

// ------------------------------------------------------------- what stays

/// The deck does not start, has no picture, no network or no way back without
/// them. Whatever they need stays as well, because apt would have to remove
/// them along with it.
const KEEP: &[&str] = &[
    "pideck",
    // Start and system.
    "initramfs-tools",
    "systemd-sysv",
    "udev",
    "dbus",
    "polkitd",
    "sudo",
    "systemd-timesyncd",
    "systemd-zram-generator",
    "zram-tools",
    "plymouth",
    "raspi-config",
    "locales",
    "keyboard-configuration",
    "console-setup",
    "ca-certificates",
    // Network. On Raspberry Pi OS the connections are kept by netplan.
    "network-manager",
    "netplan.io",
    "netplan-generator",
    "wpasupplicant",
    "openssh-server",
    "openssh-client",
    "wireless-regdb",
    "bluez",
    "bluez-firmware",
    "wireguard-tools",
    // Picture and sound.
    "sddm",
    "lightdm",
    "gdm3",
    "labwc",
    "xwayland",
    "mesa-vulkan-drivers",
    "libgl1-mesa-dri",
    "pipewire",
    "pipewire-pulse",
    "pipewire-alsa",
    "wireplumber",
    "alsa-ucm-conf",
    "alsa-utils",
    // The desktop to fall back to.
    "plasma-desktop",
    "plasma-workspace",
    "kwin-wayland",
    "raspberrypi-ui-mods",
    "xdg-desktop-portal",
];

const KEEP_FAMILIES: &[&str] = &[
    "linux-image",
    "linux-base",
    "firmware-",
    "raspberrypi-",
    "raspi-",
    "rpi-",
    "netplan",
];
/// Ordinary programs whose names sound like the system.
const NOT_FAMILY: &[&str] = &["rpi-imager", "rpi-connect", "rpi-connect-lite"];

/// What has to stay on this deck.
pub fn keep(packages: &[Package]) -> HashSet<&str> {
    // What Pi-Deck works with, but could do without.
    let ours: HashSet<&str> = packages
        .iter()
        .filter(|p| p.name == "pideck")
        .flat_map(|p| p.wants.iter().map(String::as_str))
        .collect();
    packages
        .iter()
        .filter(|p| {
            let name = p.name.as_str();
            p.vital
                || KEEP.contains(&name)
                || ours.contains(name)
                || KEEP_FAMILIES.iter().any(|f| name.starts_with(f)) && !NOT_FAMILY.contains(&name)
        })
        .map(|p| p.name.as_str())
        .collect()
}

/// What has to stay, with everything it does not work without. apt has the last
/// word, this only keeps out of the list what it would refuse anyway.
pub fn needed(packages: &[Package]) -> HashSet<&str> {
    let known: HashMap<&str, &Package> = packages.iter().map(|p| (p.name.as_str(), p)).collect();
    let mut found = HashSet::new();
    let mut open: Vec<&str> = keep(packages).into_iter().collect();
    while let Some(name) = open.pop() {
        let Some(package) = known.get(name) else {
            continue;
        };
        if !found.insert(package.name.as_str()) {
            continue;
        }
        for one in &package.needs {
            // With two of them there, one can go.
            let mut there = one.iter().filter(|n| known.contains_key(n.as_str()));
            if let (Some(only), None) = (there.next(), there.next()) {
                open.push(only);
            }
        }
    }
    found
}

/// What Pi-Deck recommends, but is not there. An update of the package does not
/// bring it, and somebody may have left it out.
pub fn missing_parts(status: &str) -> Vec<String> {
    let there = crate::catalog::installed_packages(status);
    status
        .split("\n\n")
        .find(|part| part.lines().any(|l| l == "Package: pideck"))
        .and_then(|part| part.lines().find_map(|l| l.strip_prefix("Recommends: ")))
        .into_iter()
        .flat_map(|list| list.split(','))
        .map(|one| one.split('|').filter_map(bare).collect::<Vec<_>>())
        .filter(|one| !one.iter().any(|name| there.contains(name)))
        .filter_map(|one| one.into_iter().next())
        .filter(|name| package_name(name))
        .collect()
}

/// Members of a list that goes. They were only there because of the list, but
/// nobody has asked to remove them, so they become wanted for themselves.
pub fn orphaned_members(
    packages: &[Package],
    auto: &HashSet<String>,
    going: &[String],
) -> Vec<String> {
    let mut members: Vec<String> = packages
        .iter()
        .filter(|p| p.list && going.contains(&p.name))
        .flat_map(|p| p.wants.iter())
        .filter(|name| auto.contains(*name) && !going.contains(name))
        .filter(|name| packages.iter().any(|p| p.name == **name))
        .cloned()
        .collect();
    members.sort_unstable();
    members.dedup();
    members
}

// ------------------------------------------------- what is hardly needed

/// Why a handheld can do without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Made for a large screen.
    Office,
    Mail,
    Games,
    Learning,
    /// Printers and scanners.
    Paper,
    /// Helped to set up the system.
    Setup,
    /// Books and manuals.
    Help,
    /// Pi-Deck does this itself.
    Ours,
    /// Something better for the same is there.
    Double,
    /// Typing in other scripts.
    Scripts,
}

/// Programs that belong together. Names may end with `*`.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub id: &'static str,
    /// German and English. Without it the members are named.
    pub name: Option<(&'static str, &'static str)>,
    pub why: Why,
    pub packages: &'static [&'static str],
    /// Only if one of these is there as well.
    pub instead: &'static [&'static str],
}

const fn group(
    id: &'static str,
    name: Option<(&'static str, &'static str)>,
    why: Why,
    packages: &'static [&'static str],
) -> Group {
    Group {
        id,
        name,
        why,
        packages,
        instead: &[],
    }
}

const BROWSERS: &[&str] = &[
    "chromium",
    "google-chrome-stable",
    "firefox",
    "firefox-esr",
    "brave-browser",
    "vivaldi-stable",
];

/// Only programs somebody would start. What came with them goes by itself.
pub const GROUPS: &[Group] = &[
    group(
        "libreoffice",
        Some(("LibreOffice", "LibreOffice")),
        Why::Office,
        &["libreoffice*"],
    ),
    group(
        "calligra",
        Some(("Calligra", "Calligra")),
        Why::Office,
        &["calligra*", "kexi", "calligraplan"],
    ),
    group(
        "kontact",
        Some(("Mail und Kalender von KDE", "Mail and calendar of KDE")),
        Why::Mail,
        &[
            "kontact",
            "kmail",
            "korganizer",
            "kaddressbook",
            "akregator",
            "knotes",
            "kalarm",
            "merkuro",
            "kdepim*",
            "pim-data-exporter",
            "pim-sieve-editor",
            "mbox-importer",
            "grantlee-editor",
            "zanshin",
        ],
    ),
    group(
        "mail",
        None,
        Why::Mail,
        &["thunderbird*", "evolution", "claws-mail*", "geary"],
    ),
    group(
        "kdegames",
        Some(("Spiele von KDE", "Games of KDE")),
        Why::Games,
        &[
            "kdegames*",
            "bomber",
            "bovo",
            "granatier",
            "kajongg",
            "kapman",
            "katomic",
            "kblackbox",
            "kblocks",
            "kbounce",
            "kbreakout",
            "kdiamond",
            "kfourinline",
            "kgoldrunner",
            "kigo",
            "killbots",
            "kiriki",
            "kjumpingcube",
            "klickety",
            "klines",
            "kmahjongg",
            "kmines",
            "knavalbattle",
            "knetwalk",
            "knights",
            "kolf",
            "kollision",
            "konquest",
            "kpat",
            "kreversi",
            "kshisen",
            "ksirk",
            "ksnakeduel",
            "kspaceduel",
            "ksquares",
            "ksudoku",
            "ktuberling",
            "kubrick",
            "lskat",
            "palapeli",
            "picmi",
            "skladnik",
        ],
    ),
    group(
        "gnomegames",
        Some(("Spiele von GNOME", "Games of GNOME")),
        Why::Games,
        &[
            "gnome-games*",
            "aisleriot",
            "gnome-chess",
            "gnome-mahjongg",
            "gnome-mines",
            "gnome-sudoku",
            "gnome-2048",
            "five-or-more",
            "four-in-a-row",
            "hitori",
            "iagno",
            "lightsoff",
            "quadrapassel",
            "swell-foop",
            "tali",
        ],
    ),
    group(
        "learning",
        None,
        Why::Learning,
        &[
            "scratch",
            "scratch2",
            "scratch3",
            "sonic-pi*",
            "wolfram-engine",
            "wolframscript",
            "minecraft-pi",
            "sense-emu-tools",
            "bluej",
            "greenfoot*",
            "smartsim",
            "python-games",
            "code-the-classics*",
        ],
    ),
    group(
        "kdeedu",
        Some(("Lernprogramme von KDE", "Learning with KDE")),
        Why::Learning,
        &[
            "kdeedu*",
            "artikulate",
            "blinken",
            "cantor*",
            "kalgebra",
            "kalzium",
            "kanagram",
            "kbruch",
            "kgeography",
            "khangman",
            "kig",
            "kiten",
            "klettres",
            "kmplot",
            "ktouch",
            "kturtle",
            "kwordquiz",
            "labplot",
            "minuet",
            "parley",
            "rocs",
            "step",
        ],
    ),
    group(
        "printing",
        Some(("Drucken", "Printing")),
        Why::Paper,
        &[
            "cups",
            "cups-daemon",
            "cups-browsed",
            "cups-filters",
            "print-manager",
            "system-config-printer*",
            "hplip*",
            "printer-driver-*",
            "rp-printer",
        ],
    ),
    group(
        "scanning",
        Some(("Scannen", "Scanning")),
        Why::Paper,
        &["skanlite", "skanpage", "simple-scan", "xsane", "sane-utils"],
    ),
    group(
        "setup",
        None,
        Why::Setup,
        &["piwiz", "plasma-welcome", "gnome-initial-setup"],
    ),
    group("imager", None, Why::Setup, &["rpi-imager"]),
    group(
        "books",
        None,
        Why::Help,
        &[
            "rp-bookshelf",
            "khelpcenter",
            "debian-reference*",
            "debian-faq",
            "doc-debian",
        ],
    ),
    group(
        "stores",
        Some(("Andere Paketverwaltungen", "Other package managers")),
        Why::Ours,
        &[
            "plasma-discover*",
            "packagekit",
            "packagekit-tools",
            "gnome-software*",
            "gnome-packagekit*",
            "pi-package*",
            "synaptic",
        ],
    ),
    Group {
        id: "browsers",
        name: None,
        why: Why::Double,
        packages: &[
            "konqueror",
            "falkon",
            "epiphany-browser",
            "netsurf-gtk",
            "dillo",
            "links2",
        ],
        instead: BROWSERS,
    },
    Group {
        id: "terminals",
        name: None,
        why: Why::Double,
        packages: &["xterm", "zutty", "rxvt-unicode", "mlterm*", "xiterm+thai"],
        instead: &["konsole", "foot", "lxterminal", "gnome-terminal"],
    },
    Group {
        id: "players",
        name: None,
        why: Why::Double,
        packages: &["juk", "dragonplayer", "kaffeine", "totem", "rhythmbox"],
        instead: &["vlc", "mpv", "elisa"],
    },
    group(
        "scripts",
        Some(("Tippen in anderen Schriften", "Typing in other scripts")),
        Why::Scripts,
        &[
            "mozc-*",
            "anthy*",
            "kasumi",
            "uim*",
            "hdate-applet",
            "goldendict*",
            "ibus-*",
            "fcitx*",
        ],
    ),
];

/// People who write in these languages need the tools for other scripts.
const OTHER_SCRIPTS: &[&str] = &["ja", "zh", "ko", "th", "he", "hi", "bn", "ta", "vi", "am"];

impl Group {
    pub fn has(&self, package: &str) -> bool {
        self.packages.iter().any(|name| match name.split_once('*') {
            Some((start, end)) => {
                package.len() >= start.len() + end.len()
                    && package.starts_with(start)
                    && package.ends_with(end)
            }
            None => *name == package,
        })
    }

    /// Installed packages of the group. Empty if it is not worth a word.
    pub fn members<'a>(&self, packages: &'a [Package], language: &str) -> Vec<&'a Package> {
        let needed = self.why == Why::Scripts && OTHER_SCRIPTS.contains(&language);
        let alone = !self.instead.is_empty()
            && !packages
                .iter()
                .any(|p| self.instead.contains(&p.name.as_str()));
        if needed || alone {
            return Vec::new();
        }
        packages.iter().filter(|p| self.has(&p.name)).collect()
    }
}

/// `de` from `LANG=de_DE.UTF-8`, as in `/etc/default/locale`.
pub fn language(locale: &str) -> &str {
    locale
        .lines()
        .find_map(|l| l.trim().strip_prefix("LANG="))
        .map(|value| value.trim_matches('"'))
        .and_then(|value| value.split(['_', '.']).next())
        .unwrap_or("en")
}

// ---------------------------------------------------------------- entries

/// An entry of the menu, as far as it is needed here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Name of the file, which is how the interface knows programs.
    pub file: String,
    pub name: String,
    pub name_de: String,
    pub about: String,
    pub about_de: String,
    pub icon: String,
}

/// `None` if nobody gets to see it.
pub fn read_entry(file: &str, text: &str) -> Option<Entry> {
    let mut values: HashMap<&str, &str> = HashMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if inside && !line.starts_with('#') {
            if let Some((key, value)) = line.split_once('=') {
                values.entry(key.trim()).or_insert(value.trim());
            }
        }
    }
    let get = |key: &str| values.get(key).copied().unwrap_or_default();
    let hidden = ["NoDisplay", "Hidden"]
        .iter()
        .any(|key| get(key).eq_ignore_ascii_case("true"));
    if hidden || get("Type") != "Application" || get("Name").is_empty() {
        return None;
    }
    let german = |key: &str, other: &str| match values.get(format!("{key}[de]").as_str()) {
        Some(text) => (*text).to_owned(),
        None => other.to_owned(),
    };
    Some(Entry {
        file: file.into(),
        name: get("Name").into(),
        name_de: german("Name", get("Name")),
        about: get("Comment").into(),
        about_de: german("Comment", get("Comment")),
        icon: get("Icon").into(),
    })
}

/// The entries of the menu a package has brought, from the list of its files
/// that dpkg keeps. The one that gives its name to the package comes first.
fn entries_in(list: &Path, package: &str, applications: &Path) -> Vec<Entry> {
    const PLACE: &str = "/usr/share/applications/";
    // Names of files may hold anything, but not those we look for.
    let bytes = std::fs::read(list).unwrap_or_default();
    let mut entries: Vec<Entry> = String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|line| line.strip_prefix(PLACE))
        .filter(|name| name.ends_with(".desktop") && !name.contains('/'))
        .filter_map(|name| {
            let content = std::fs::read(applications.join(name)).ok()?;
            read_entry(name, &String::from_utf8_lossy(&content))
        })
        .collect();
    entries.sort_by_cached_key(|e| {
        let stem = e.file.trim_end_matches(".desktop").to_lowercase();
        let own = stem == package || stem.ends_with(&format!(".{package}"));
        (!own, e.file.len(), e.file.clone())
    });
    entries
}

/// The entries of the menu of one package.
pub fn entries_of(info: &Path, package: &str, applications: &Path) -> Vec<Entry> {
    ["", ":arm64", ":amd64", ":all"]
        .iter()
        .map(|end| info.join(format!("{package}{end}.list")))
        .find(|list| list.exists())
        .map(|list| entries_in(&list, package, applications))
        .unwrap_or_default()
}

/// Which package brought which entries of the menu.
pub fn entries_by_package(info: &Path, applications: &Path) -> BTreeMap<String, Vec<Entry>> {
    let mut found = BTreeMap::new();
    let Ok(files) = std::fs::read_dir(info) else {
        return found;
    };
    for file in files.flatten() {
        let name = file.file_name();
        let Some(package) = name.to_str().and_then(|n| n.strip_suffix(".list")) else {
            continue;
        };
        // Some have the architecture behind their name.
        let package = package.split(':').next().unwrap_or(package);
        let entries = entries_in(&file.path(), package, applications);
        if !entries.is_empty() {
            found.insert(package.to_owned(), entries);
        }
    }
    found
}

/// Programs from Flathub. `size` measures a directory.
pub fn flatpaks(home: &Path, size: impl Fn(&Path) -> u64) -> Vec<Item> {
    let Ok(apps) = std::fs::read_dir(home.join("app")) else {
        return Vec::new();
    };
    apps.flatten()
        .filter_map(|app| {
            let id = app.file_name().into_string().ok()?;
            if !flatpak_id(&id) {
                return None;
            }
            let file = format!("{id}.desktop");
            let text = std::fs::read_to_string(home.join("exports/share/applications").join(&file))
                .unwrap_or_default();
            let entry = read_entry(&file, &text).unwrap_or_else(|| Entry {
                name: id.clone(),
                name_de: id.clone(),
                ..Entry::default()
            });
            Some(Item {
                id: format!("flatpak:{id}"),
                kind: Kind::Program,
                name: entry.name,
                name_de: entry.name_de,
                about: entry.about,
                about_de: entry.about_de,
                icon: entry.icon,
                entries: vec![file],
                size: size(&app.path()),
                why: None,
                members: Vec::new(),
            })
        })
        .collect()
}

// --------------------------------------------------------------- the list

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Several programs that a handheld hardly needs.
    Group,
    /// Something with an entry in the menu.
    Program,
    /// Something somebody has installed for the command line.
    Package,
}

/// One line of the page that tidies up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Item {
    /// See [`Pick`].
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub name_de: String,
    pub about: String,
    pub about_de: String,
    pub icon: String,
    /// Files of its entries in the menu.
    pub entries: Vec<String>,
    /// What it takes itself, in bytes.
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
    /// Packages of a group.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
}

/// The first few names.
fn some_of<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    let mut text = names[..names.len().min(3)].join(", ");
    if names.len() > 3 {
        text += " …";
    }
    text
}

/// Everything that could go. What has to stay is not on the list.
pub fn list(
    packages: &[Package],
    auto: &HashSet<String>,
    mut entries: BTreeMap<String, Vec<Entry>>,
    language: &str,
) -> Vec<Item> {
    let stays = needed(packages);
    let mut items = Vec::new();
    for group in GROUPS {
        let members: Vec<&Package> = group
            .members(packages, language)
            .into_iter()
            .filter(|p| !stays.contains(p.name.as_str()))
            .collect();
        if members.is_empty() {
            continue;
        }
        let (de, en) = match group.name {
            Some((de, en)) => (de.to_owned(), en.to_owned()),
            None => {
                let named: Vec<&Entry> = members
                    .iter()
                    .filter_map(|p| entries.get(&p.name)?.first())
                    .collect();
                if named.is_empty() {
                    let names = members.iter().map(|p| p.name.as_str());
                    (some_of(names.clone()), some_of(names))
                } else {
                    (
                        some_of(named.iter().map(|e| e.name_de.as_str())),
                        some_of(named.iter().map(|e| e.name.as_str())),
                    )
                }
            }
        };
        items.push(Item {
            id: format!("group:{}", group.id),
            kind: Kind::Group,
            name: en,
            name_de: de,
            about: String::new(),
            about_de: String::new(),
            icon: members
                .iter()
                .filter_map(|p| entries.get(&p.name)?.first())
                .map(|e| e.icon.clone())
                .next()
                .unwrap_or_default(),
            entries: members
                .iter()
                .filter_map(|p| entries.get(&p.name))
                .flatten()
                .map(|e| e.file.clone())
                .collect(),
            size: members.iter().map(|p| p.kilobytes * 1024).sum(),
            why: Some(group.why),
            members: members.iter().map(|p| p.name.clone()).collect(),
        });
    }
    for package in packages
        .iter()
        .filter(|p| !stays.contains(p.name.as_str()) && !p.list)
    {
        let own = entries.remove(&package.name).unwrap_or_default();
        let (kind, first) = match own.first() {
            Some(first) => (Kind::Program, first.clone()),
            None if package.library || auto.contains(&package.name) => continue,
            None => (
                Kind::Package,
                Entry {
                    name: package.name.clone(),
                    name_de: package.name.clone(),
                    about: package.summary.clone(),
                    about_de: package.summary.clone(),
                    ..Entry::default()
                },
            ),
        };
        items.push(Item {
            id: format!("apt:{}", package.name),
            kind,
            name: first.name,
            name_de: first.name_de,
            about: first.about,
            about_de: first.about_de,
            icon: first.icon,
            entries: own.into_iter().map(|e| e.file).collect(),
            size: package.kilobytes * 1024,
            why: None,
            members: Vec::new(),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = "Package: konqueror\nStatus: install ok installed\nPriority: optional\nSection: kde\nInstalled-Size: 14000\nDepends: libc6 (>= 2.38), kio6, libkf6konq7 (= 4:25.04)\nDescription: advanced file manager and web browser\n Long text: with a colon.\n\n\
        Package: kde-standard\nStatus: install ok installed\nPriority: optional\nSection: metapackages\nInstalled-Size: 14\nDepends: kde-plasma-desktop (>= 5:142), konqueror, kwrite | kate\nDescription: KDE Plasma Desktop and standard set of applications\n\n\
        Package: kate\nStatus: install ok installed\nPriority: optional\nSection: kde\nInstalled-Size: 9000\nDescription: powerful text editor\n\n\
        Package: libkf6konq7\nStatus: install ok installed\nPriority: optional\nSection: libs\nInstalled-Size: 300\nDescription: core libraries for Konqueror\n\n\
        Package: network-manager\nStatus: install ok installed\nPriority: optional\nSection: net\nInstalled-Size: 9000\nDescription: network management framework\n\n\
        Package: linux-image-6.18.65+rpt-rpi-2712\nStatus: install ok installed\nPriority: optional\nSection: kernel\nInstalled-Size: 40000\nDescription: Linux\n\n\
        Package: libc6\nStatus: install ok installed\nPriority: optional\nImportant: yes\nMulti-Arch: same\nInstalled-Size: 24000\nDescription: GNU C Library\n\n\
        Package: pideck\nStatus: install ok installed\nPriority: optional\nInstalled-Size: 9000\nDepends: libc6, labwc (>= 0.8)\nRecommends: git, ffmpeg\nDescription: Interface\n\n\
        Package: git\nStatus: install ok installed\nPriority: optional\nInstalled-Size: 50000\nDescription: version control\n\n\
        Package: htop\nStatus: install ok installed\nPriority: optional\nInstalled-Size: 400\nDescription: interactive processes viewer\n\n\
        Package: gone\nStatus: deinstall ok config-files\nPriority: optional\nInstalled-Size: 400\nDescription: was here\n";
    const AUTO: &str = "Package: konqueror\nArchitecture: arm64\nAuto-Installed: 1\n\n\
        Package: kate\nArchitecture: arm64\nAuto-Installed: 1\n\n\
        Package: libkf6konq7\nArchitecture: arm64\nAuto-Installed: 1\n\n\
        Package: htop\nArchitecture: arm64\nAuto-Installed: 0\n\n";

    #[test]
    fn reads_what_dpkg_knows() {
        let packages = read_packages(STATUS);
        assert_eq!(packages.len(), 10);
        let konqueror = &packages[0];
        assert_eq!(konqueror.kilobytes, 14000);
        assert_eq!(konqueror.wants, ["libc6", "kio6", "libkf6konq7"]);
        assert_eq!(konqueror.summary, "advanced file manager and web browser");
        assert!(!konqueror.vital && !konqueror.list);
        assert!(packages[1].list);
        assert_eq!(
            packages[1].wants,
            ["kde-plasma-desktop", "konqueror", "kwrite", "kate"]
        );
        let auto = read_auto(AUTO);
        assert!(auto.contains("kate") && !auto.contains("htop"));
    }

    #[test]
    fn the_system_stays() {
        let packages = read_packages(STATUS);
        let stays = keep(&packages);
        for name in [
            "network-manager",
            "linux-image-6.18.65+rpt-rpi-2712",
            "libc6",
            "pideck",
            // Pi-Deck can do without, but does less then.
            "git",
        ] {
            assert!(stays.contains(name), "{name}");
        }
        assert!(!stays.contains("konqueror") && !stays.contains("htop"));
        let imager = Package {
            name: "rpi-imager".into(),
            ..Package::default()
        };
        assert!(keep(&[imager]).is_empty());
    }

    #[test]
    fn knows_which_parts_are_missing() {
        assert_eq!(missing_parts(STATUS), ["ffmpeg"]);
        let other = STATUS.replace("git, ffmpeg", "git, ffmpeg | htop, -y");
        assert!(missing_parts(&other).is_empty());
        assert!(missing_parts("").is_empty());
    }

    #[test]
    fn what_the_system_needs_stays_too() {
        let package = |name: &str, depends: &str| {
            format!("Package: {name}\nStatus: install ok installed\nDepends: {depends}\n\n")
        };
        let status = [
            package(
                "plasma-desktop",
                "systemsettings (>= 6), konsole | foot, gone | kinfocenter",
            ),
            package("systemsettings", "libkf6 (= 1)"),
            package("libkf6", ""),
            package("konsole", "libkf6"),
            package("foot", ""),
            package("kinfocenter", ""),
            package("kate", "libkf6"),
        ]
        .concat();
        let packages = read_packages(&status);
        let mut stays: Vec<&str> = needed(&packages).into_iter().collect();
        stays.sort_unstable();
        assert_eq!(
            stays,
            ["kinfocenter", "libkf6", "plasma-desktop", "systemsettings"]
        );
    }

    #[test]
    fn a_list_that_goes_leaves_its_members() {
        let packages = read_packages(STATUS);
        let auto = read_auto(AUTO);
        let going = ["konqueror", "kde-standard"].map(String::from);
        assert_eq!(orphaned_members(&packages, &auto, &going), ["kate"]);
        // An ordinary program takes along what only it needed.
        assert!(orphaned_members(&packages, &auto, &going[..1]).is_empty());
        let marked = mark_wanted(AUTO, &["kate".into()]);
        assert!(!read_auto(&marked).contains("kate"));
        assert!(read_auto(&marked).contains("konqueror"));
    }

    #[test]
    fn a_wish_is_one_real_name() {
        for good in ["apt:krita", "apt:g++", "flatpak:org.kde.krita"] {
            assert!(check_wish(good).is_ok(), "{good}");
        }
        for bad in [
            "krita",
            "apt:krita-",
            "apt:Krita",
            "apt:--purge",
            "apt:krit*",
            "apt:krita=1.0",
            "apt:./krita.deb",
            "group:libreoffice",
            "flatpak:krita",
            "flatpak:org.kde.krita//beta",
        ] {
            assert!(check_wish(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_names_reach_the_command_line() {
        for id in ["apt:xiterm+thai", "flatpak:org.ppsspp.PPSSPP", "group:mail"] {
            assert!(Pick::parse(id).is_ok(), "{id}");
        }
        for id in [
            "apt:",
            "apt:-y",
            "apt:foo bar",
            "apt:foo;reboot",
            "apt:Foo",
            "apt:../x",
            "flatpak:--all",
            "flatpak:org.-x.y",
            "flatpak:one.two",
            "group:none",
            "konqueror",
            "deb:foo",
        ] {
            assert!(Pick::parse(id).is_err(), "{id}");
        }
        assert!(check_picks(&[]).is_err());
        assert!(check_picks(&vec!["apt:foo".to_owned(); 81]).is_err());
    }

    #[test]
    fn groups_are_consistent() {
        let mut ids = HashSet::new();
        for group in GROUPS {
            assert!(ids.insert(group.id), "{} is there twice", group.id);
            for name in group.packages {
                let plain = name.replace('*', "");
                assert!(package_name(&plain) || plain.ends_with('-'), "{name}");
                assert!(!KEEP.contains(name), "{name} has to stay");
            }
        }
        let office = &GROUPS[0];
        assert!(office.has("libreoffice-writer") && office.has("libreoffice"));
        assert!(!office.has("ure"));
    }

    #[test]
    fn suggests_only_what_can_be_spared() {
        let mut packages = read_packages(STATUS);
        let browsers = GROUPS.iter().find(|g| g.id == "browsers").unwrap();
        assert!(browsers.members(&packages, "de").is_empty());
        packages.push(Package {
            name: "chromium".into(),
            ..Package::default()
        });
        assert_eq!(browsers.members(&packages, "de")[0].name, "konqueror");

        let scripts = GROUPS.iter().find(|g| g.id == "scripts").unwrap();
        packages.push(Package {
            name: "uim-mozc".into(),
            ..Package::default()
        });
        assert_eq!(scripts.members(&packages, "de").len(), 1);
        assert!(scripts.members(&packages, "ja").is_empty());
        assert_eq!(language("LANG=\"de_DE.UTF-8\"\nLC_ALL=\n"), "de");
        assert_eq!(language(""), "en");
    }

    #[test]
    fn reads_entries_of_the_menu() {
        let text = "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nComment=Look around\nIcon=folder\n[Desktop Action new]\nName=New window\n";
        let entry = read_entry("files.desktop", text).unwrap();
        assert_eq!(entry.name, "Files");
        assert_eq!(entry.name_de, "Dateien");
        assert_eq!(entry.about_de, "Look around");
        assert!(read_entry("x", &text.replace("[Desktop Action", "NoDisplay=true\n[X")).is_none());
        assert!(read_entry("x", "[Desktop Entry]\nType=Link\nName=X\n").is_none());
    }

    #[test]
    fn lists_what_could_go() {
        let dir = tempfile::tempdir().unwrap();
        let info = dir.path().join("info");
        let applications = dir.path().join("applications");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::create_dir_all(&applications).unwrap();
        std::fs::write(
            info.join("konqueror.list"),
            "/.\n/usr/bin/konqueror\n/usr/share/applications/kfmclient.desktop\n/usr/share/applications/org.kde.konqueror.desktop\n",
        )
        .unwrap();
        std::fs::write(
            info.join("libkf6konq7:arm64.list"),
            "/usr/lib/x\n/usr/share/applications/sub/none.desktop\n",
        )
        .unwrap();
        for (file, name) in [
            ("kfmclient.desktop", "Client"),
            ("org.kde.konqueror.desktop", "Konqueror"),
        ] {
            let text = format!("[Desktop Entry]\nType=Application\nName={name}\nIcon=konqueror\n");
            std::fs::write(applications.join(file), text).unwrap();
        }
        let packages = read_packages(STATUS);
        let entries = entries_by_package(&info, &applications);
        let items = list(&packages, &read_auto(AUTO), entries, "de");
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        // Neither what has to stay nor what others have brought.
        assert_eq!(ids, ["apt:konqueror", "apt:htop"]);
        assert_eq!(items[0].name, "Konqueror");
        assert_eq!(items[0].kind, Kind::Program);
        assert_eq!(items[0].entries.len(), 2);
        assert_eq!(items[1].kind, Kind::Package);
        assert_eq!(items[1].about, "interactive processes viewer");
    }
}
