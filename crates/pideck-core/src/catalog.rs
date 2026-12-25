//! The programs Pi-Deck offers to install, and how to read what apt says
//! about them. The list is fixed: nobody can make the daemon install anything
//! else.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    Games,
    Web,
    /// Letters, documents, pictures: what every computer needs.
    Office,
    Media,
    Code,
    Tools,
    /// Work in the background as soon as they are installed.
    Services,
    Desktops,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Packages from the sources the system already has.
    Apt(&'static [&'static str]),
    /// An application from Flathub.
    Flatpak(&'static str),
    /// Signed sources of the maker. The key has to have this fingerprint.
    Repository {
        package: &'static str,
        key_url: &'static str,
        fingerprint: &'static str,
        source: &'static str,
    },
    /// A package from the maker, which also sets up its updates.
    Download {
        package: &'static str,
        url: &'static str,
    },
    /// Packages in an archive of the latest release of a project on GitHub. The
    /// checksum GitHub has for the archive has to fit.
    Release {
        /// The one that shows whether it is installed. All names begin with
        /// the part before the first hyphen.
        package: &'static str,
        project: &'static str,
        /// How the name of the archive ends.
        archive: &'static str,
    },
    /// Packages of the system and an entry among the programs. Its maker has no
    /// package, so `pideckctl` fetches the program into the home folder of the
    /// user when it is started for the first time.
    Entry {
        packages: &'static [&'static str],
        file: &'static str,
        text: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub origin: Origin,
    pub de: &'static str,
    pub en: &'static str,
}

const fn app(
    id: &'static str,
    name: &'static str,
    group: Group,
    origin: Origin,
    de: &'static str,
    en: &'static str,
) -> App {
    App {
        id,
        name,
        group,
        origin,
        de,
        en,
    }
}

pub const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

use Group::{Code, Desktops, Games, Media, Office, Services, Tools, Web};
use Origin::{Apt, Download, Entry, Flatpak, Release, Repository};

pub const APPS: &[App] = &[
    app(
        "ppsspp",
        "PPSSPP",
        Games,
        Flatpak("org.ppsspp.PPSSPP"),
        "PSP-Emulator",
        "PSP emulator",
    ),
    app(
        "retroarch",
        "RetroArch",
        Games,
        Flatpak("org.libretro.RetroArch"),
        "Viele alte Konsolen in einem",
        "Many old consoles in one",
    ),
    app(
        "moonlight",
        "Moonlight",
        Games,
        Flatpak("com.moonlight_stream.Moonlight"),
        "Spiele vom PC streamen",
        "Stream games from the PC",
    ),
    app(
        "dolphin-emu",
        "Dolphin",
        Games,
        Apt(&["dolphin-emu"]),
        "GameCube und Wii",
        "GameCube and Wii",
    ),
    app(
        "mgba",
        "mGBA",
        Games,
        Apt(&["mgba-qt"]),
        "Game Boy Advance",
        "Game Boy Advance",
    ),
    app(
        "scummvm",
        "ScummVM",
        Games,
        Apt(&["scummvm"]),
        "Klassische Abenteuerspiele",
        "Classic adventure games",
    ),
    app(
        "supertuxkart",
        "SuperTuxKart",
        Games,
        Apt(&["supertuxkart"]),
        "Freies Rennspiel",
        "Free racing game",
    ),
    app(
        "dosbox-x",
        "DOSBox-X",
        Games,
        Apt(&["dosbox-x"]),
        "Spiele aus der DOS-Zeit",
        "Games from the days of DOS",
    ),
    app(
        "steam",
        "Steam",
        Games,
        Entry {
            // What the client looks for on the system, the rest it brings.
            packages: &[
                "libarchive-tools",
                "dbus-x11",
                "libegl1",
                "libgl1",
                "libdbus-glib-1-2",
                "libgtk2.0-0t64",
                "libibus-1.0-5",
                "libnm0",
                "libnss3",
                "libva2",
                "libva-drm2",
                "libva-x11-2",
                "libvdpau1",
                "libvpx9",
                "libvulkan1",
                "mesa-vulkan-drivers",
                "xwayland",
            ],
            file: "pideck-steam.desktop",
            text: "[Desktop Entry]\nType=Application\nName=Steam\n\
                Comment=Fetches the client from Valve at the first start\n\
                Comment[de]=Holt den Client beim ersten Start von Valve\n\
                Exec=pideckctl steam start %u\nIcon=applications-games\n\
                Categories=Game;\nMimeType=x-scheme-handler/steam;\n",
        },
        "Beta für ARM, nur für leichte Spiele",
        "Beta for ARM, only for light games",
    ),
    app(
        "wine",
        "Wine",
        Tools,
        Release {
            package: "hangover-wine",
            project: "AndreRH/hangover",
            archive: "_debian13_trixie_arm64.tar",
        },
        "Programme für Windows starten",
        "Runs programs for Windows",
    ),
    app(
        "chrome",
        "Google Chrome",
        Web,
        Download {
            package: "google-chrome-stable",
            url: "https://dl.google.com/linux/direct/google-chrome-stable_current_arm64.deb",
        },
        "Browser mit Google-Konto",
        "Browser with Google account",
    ),
    app(
        "chromium",
        "Chromium",
        Web,
        Apt(&["chromium"]),
        "Freier Browser",
        "Free browser",
    ),
    app(
        "firefox",
        "Firefox ESR",
        Web,
        Apt(&["firefox-esr"]),
        "Browser von Mozilla",
        "Browser by Mozilla",
    ),
    app(
        "kdeconnect",
        "KDE Connect",
        Web,
        Apt(&["kdeconnect"]),
        "Verbindung zum Handy",
        "Connects to your phone",
    ),
    app(
        "telegram",
        "Telegram",
        Web,
        Flatpak("org.telegram.desktop"),
        "Nachrichten und Gruppen",
        "Messages and groups",
    ),
    app(
        "libreoffice",
        "LibreOffice",
        Office,
        Apt(&[
            "libreoffice-writer",
            "libreoffice-calc",
            "libreoffice-impress",
            "libreoffice-gtk3",
            "libreoffice-l10n-de",
        ]),
        "Texte, Tabellen und Folien",
        "Texts, tables and slides",
    ),
    app(
        "thunderbird",
        "Thunderbird",
        Office,
        Apt(&["thunderbird", "thunderbird-l10n-de"]),
        "E-Mail und Kalender",
        "Mail and calendar",
    ),
    app(
        "evince",
        "Evince",
        Office,
        Apt(&["evince"]),
        "PDF lesen, blättert mit dem Finger",
        "Reads PDF, turns pages by touch",
    ),
    app(
        "xournalpp",
        "Xournal++",
        Office,
        Apt(&["xournalpp"]),
        "Notizen von Hand, auch auf PDF",
        "Notes by hand, on PDF too",
    ),
    app(
        "mousepad",
        "Mousepad",
        Office,
        Apt(&["mousepad"]),
        "Schlanker Texteditor",
        "Small text editor",
    ),
    app(
        "calculator",
        "GNOME Calculator",
        Office,
        Apt(&["gnome-calculator"]),
        "Taschenrechner, rechnet auch um",
        "Calculator, converts units too",
    ),
    app(
        "qimgv",
        "qimgv",
        Office,
        Apt(&["qimgv"]),
        "Bilder ansehen",
        "Shows pictures",
    ),
    app(
        "gimp",
        "GIMP",
        Office,
        Apt(&["gimp"]),
        "Bilder bearbeiten",
        "Edits pictures",
    ),
    app(
        "celluloid",
        "Celluloid",
        Media,
        Apt(&["celluloid"]),
        "Videos und Musik, schlicht",
        "Films and music, plain",
    ),
    app(
        "kodi",
        "Kodi",
        Media,
        Apt(&["kodi"]),
        "Medienzentrale für Touch",
        "Media centre for touch",
    ),
    app(
        "vlc",
        "VLC",
        Media,
        Apt(&["vlc"]),
        "Spielt fast alles ab",
        "Plays nearly everything",
    ),
    app(
        "mpv",
        "mpv",
        Media,
        Apt(&["mpv"]),
        "Sparsamer Videoplayer",
        "Lean video player",
    ),
    app(
        "code",
        "VS Code",
        Code,
        // From the sources of Raspberry Pi OS.
        Apt(&["code"]),
        "Editor mit Erweiterungen",
        "Editor with extensions",
    ),
    app(
        "geany",
        "Geany",
        Code,
        Apt(&["geany"]),
        "Schlanke Entwicklungsumgebung",
        "Lean development environment",
    ),
    app(
        "thonny",
        "Thonny",
        Code,
        Apt(&["thonny"]),
        "Python und MicroPython, auch für ESP32",
        "Python and MicroPython, also for ESP32",
    ),
    app(
        "neovim",
        "Neovim",
        Code,
        Apt(&["neovim"]),
        "Editor im Terminal",
        "Editor in the terminal",
    ),
    app(
        "lazygit",
        "lazygit",
        Code,
        Apt(&["lazygit"]),
        "Git bequem im Terminal",
        "Git made easy in the terminal",
    ),
    app(
        "gh",
        "GitHub CLI",
        Code,
        Apt(&["gh"]),
        "Anmelden und Pull Requests bei GitHub",
        "Signing in and pull requests on GitHub",
    ),
    app(
        "picocom",
        "picocom",
        Code,
        Apt(&["picocom"]),
        "Serieller Monitor für ESP32 und Arduino",
        "Serial monitor for ESP32 and Arduino",
    ),
    app(
        "esptool",
        "esptool",
        Code,
        Apt(&["esptool"]),
        "Firmware auf ESP32 und ESP8266 laden",
        "Load firmware onto ESP32 and ESP8266",
    ),
    app(
        "tmux",
        "tmux",
        Code,
        Apt(&["tmux"]),
        "Mehrere Terminals in einem",
        "Several terminals in one",
    ),
    app(
        "foot",
        "foot",
        Tools,
        Apt(&["foot"]),
        "Schnelles Terminal",
        "Quick terminal",
    ),
    app(
        "btop",
        "btop",
        Tools,
        Apt(&["btop"]),
        "Systemmonitor im Terminal",
        "System monitor in the terminal",
    ),
    app(
        "kate",
        "Kate",
        Code,
        Apt(&["kate"]),
        "Editor für Text und Code",
        "Editor for text and code",
    ),
    app(
        "gparted",
        "GParted",
        Tools,
        Apt(&["gparted"]),
        "Laufwerke einteilen",
        "Partition drives",
    ),
    app(
        "remmina",
        "Remmina",
        Tools,
        Apt(&["remmina"]),
        "Fernzugriff auf andere Rechner",
        "Remote access to other computers",
    ),
    app(
        "ddcutil",
        "ddcutil",
        Tools,
        Apt(&["ddcutil"]),
        "Helligkeit von HDMI-Displays",
        "Brightness of HDMI displays",
    ),
    app(
        "claude-code",
        "Claude Code",
        Code,
        // https://code.claude.com/docs/en/setup
        Repository {
            package: "claude-code",
            key_url: "https://downloads.claude.ai/keys/claude-code.asc",
            fingerprint: "31DDDE24DDFAB679F42D7BD2BAA929FF1A7ECACE",
            source: "deb [signed-by=/etc/apt/keyrings/claude-code.asc] https://downloads.claude.ai/claude-code/apt/stable stable main",
        },
        "KI-Assistent, braucht ein eigenes Konto",
        "AI assistant, needs an account of your own",
    ),
    app(
        "unattended-upgrades",
        "Security updates",
        Services,
        Apt(&["unattended-upgrades"]),
        "Kommen jede Nacht von selbst",
        "Arrive by themselves every night",
    ),
    app(
        "avahi",
        "Avahi",
        Services,
        Apt(&["avahi-daemon", "libnss-mdns"]),
        "Das Deck als name.local im Heimnetz",
        "The deck as name.local at home",
    ),
    app(
        "earlyoom",
        "EarlyOOM",
        Services,
        Apt(&["earlyoom"]),
        "Greift ein, bevor der RAM voll ist",
        "Steps in before the memory is full",
    ),
    app(
        "fail2ban",
        "Fail2ban",
        Services,
        Apt(&["fail2ban"]),
        "Sperrt aus, wer SSH-Passwörter rät",
        "Locks out who guesses SSH passwords",
    ),
    app(
        "cockpit",
        "Cockpit",
        Services,
        Apt(&["cockpit"]),
        "Das Deck im Browser, Port 9090",
        "The deck in a browser, port 9090",
    ),
    app(
        "docker",
        "Docker",
        Services,
        Apt(&["docker.io", "docker-compose"]),
        "Container, mit Compose",
        "Containers, with Compose",
    ),
    app(
        "node-exporter",
        "Node Exporter",
        Services,
        Apt(&["prometheus-node-exporter"]),
        "Messwerte für Prometheus und Grafana",
        "Readings for Prometheus and Grafana",
    ),
    app(
        "smartd",
        "SMART",
        Services,
        Apt(&["smartmontools"]),
        "Achtet auf die Gesundheit der SSD",
        "Watches the health of the SSD",
    ),
    app(
        "xfce",
        "XFCE",
        Desktops,
        Apt(&["xfce4"]),
        "Leicht und klassisch",
        "Light and classic",
    ),
    app(
        "lxqt",
        "LXQt",
        Desktops,
        Apt(&["lxqt"]),
        "Sehr sparsam",
        "Very lean",
    ),
    app(
        "sway",
        "Sway",
        Desktops,
        Apt(&["sway"]),
        "Kacheln, für die Tastatur",
        "Tiles, for the keyboard",
    ),
    app(
        "labwc",
        "labwc",
        Desktops,
        Apt(&["labwc"]),
        "Fenster ohne Ballast",
        "Windows without ballast",
    ),
];

/// Where the key of a repository is kept.
pub fn keyring(package: &str) -> String {
    format!("/etc/apt/keyrings/{package}.asc")
}

/// Programs for Intel processors expect small pages. The usual kernel of the
/// Pi 5 has larger ones.
pub fn needs_small_pages(id: &str) -> bool {
    matches!(id, "steam" | "wine")
}

/// An archive that belongs to a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Finds it in what GitHub says about a release.
pub fn archive_of(answer: &str, project: &str, ending: &str) -> Option<Archive> {
    #[derive(Deserialize)]
    struct Answer {
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
        #[serde(default)]
        digest: Option<String>,
        #[serde(default)]
        size: u64,
    }
    let answer: Answer = serde_json::from_str(answer).ok()?;
    let one = answer
        .assets
        .into_iter()
        .find(|a| a.name.ends_with(ending))?;
    let sha256 = one.digest?.strip_prefix("sha256:")?.to_lowercase();
    let home = format!("https://github.com/{project}/releases/download/");
    let sound = one.browser_download_url.starts_with(&home)
        && sha256.len() == 64
        && sha256.chars().all(|c| c.is_ascii_hexdigit());
    sound.then_some(Archive {
        url: one.browser_download_url,
        sha256,
        size: one.size,
    })
}

/// Files of an archive that are packages of this family. Anything with a
/// strange name spoils the whole archive.
pub fn packages_in(listing: &str, family: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for line in listing.lines().filter(|l| !l.ends_with('/')) {
        let path = line.strip_prefix("./").unwrap_or(line);
        let plain = !path.starts_with(['-', '/'])
            && path.split('/').all(|part| !part.is_empty() && part != "..")
            && path
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._+~-".contains(c));
        if !plain {
            return None;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        if name.ends_with(".deb") && name.starts_with(family) && !name.contains("-dbg") {
            found.push(line.to_owned());
        }
    }
    (!found.is_empty()).then_some(found)
}

pub fn find(id: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.id == id)
}

/// Whether an app is there or not, for the journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppState {
    pub id: String,
    pub installed: bool,
    /// Packages that came with it and go with it again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<String>,
}

/// Names of packages with their versions, for the journal.
pub type Versions = std::collections::BTreeMap<String, String>;

/// Versions before and after, from the output of `apt-get --simulate upgrade`.
/// Something that is new has no version before.
pub fn upgrade_versions(text: &str) -> (Versions, Versions) {
    let mut before = Versions::new();
    let mut after = Versions::new();
    for line in text.lines() {
        // "Inst name [old version] (new version …)"
        let Some((name, rest)) = line.strip_prefix("Inst ").and_then(|l| l.split_once(' ')) else {
            continue;
        };
        let rest = match rest.strip_prefix('[').and_then(|r| r.split_once("] ")) {
            Some((old, rest)) => {
                before.insert(name.into(), old.into());
                rest
            }
            None => rest,
        };
        let new = rest.trim_start_matches('(').split([' ', ')']).next();
        after.insert(name.into(), new.unwrap_or_default().into());
    }
    (before, after)
}

/// A program of Flatpak that has a new version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatpakUpdate {
    pub id: String,
    pub version: String,
    /// Bytes to download.
    pub download: u64,
}

/// Reads `flatpak remote-ls --updates --columns=application,version,download-size`.
/// Its columns are separated by tabs, and not everything has a version.
pub fn flatpak_updates(text: &str) -> Vec<FlatpakUpdate> {
    text.lines()
        .filter_map(|line| {
            let mut columns = line.split('\t').map(str::trim);
            let id = columns.next().filter(|id| id.contains('.'))?;
            let version = columns.next().unwrap_or_default();
            Some(FlatpakUpdate {
                id: id.to_owned(),
                version: if version.is_empty() { "?" } else { version }.to_owned(),
                download: bytes(columns.next().unwrap_or_default()),
            })
        })
        .collect()
}

/// `25.3 MB`, with an ordinary space or one that does not break.
fn bytes(text: &str) -> u64 {
    let Some((number, unit)) = text.split_once([' ', '\u{a0}', '\u{202f}', '?']) else {
        return 0;
    };
    let factor = match unit.trim().to_lowercase().as_str() {
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        _ => 1.0,
    };
    (number.replace(',', ".").parse::<f64>().unwrap_or(0.0) * factor) as u64
}

/// What people call a program of Flatpak.
pub fn flatpak_name(id: &str) -> &str {
    APPS.iter()
        .find(|app| matches!(app.origin, Flatpak(own) if own == id))
        .map_or(id, |app| app.name)
}

/// What apt would do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub install: Vec<String>,
    pub upgrade: Vec<String>,
    pub remove: Vec<String>,
}

impl Plan {
    /// Reads the output of `apt-get --simulate`.
    pub fn parse(text: &str) -> Self {
        let mut plan = Self::default();
        for line in text.lines() {
            let mut words = line.split(' ');
            let (Some(verb), Some(name)) = (words.next(), words.next()) else {
                continue;
            };
            let name = name.to_owned();
            match verb {
                // "Inst name [old version] (new version …)"
                "Inst" if words.next().is_some_and(|w| w.starts_with('[')) => {
                    plan.upgrade.push(name);
                }
                "Inst" => plan.install.push(name),
                "Remv" | "Purg" => plan.remove.push(name),
                _ => {}
            }
        }
        plan
    }

    /// Packages that would go although nobody asked for it.
    pub fn collateral(&self, expected: &[String]) -> Vec<String> {
        self.remove
            .iter()
            .filter(|name| !expected.contains(name))
            .cloned()
            .collect()
    }
}

/// Bytes to download, from the output of `apt-get --print-uris`.
pub fn download_size(text: &str) -> u64 {
    text.lines()
        .filter(|l| l.starts_with('\''))
        .filter_map(|l| l.split(' ').nth(2)?.parse::<u64>().ok())
        .sum()
}

/// Bytes on the disk, from the output of `apt-cache show`.
pub fn unpacked_size(text: &str) -> u64 {
    text.lines()
        .filter_map(|l| l.strip_prefix("Installed-Size: ")?.parse::<u64>().ok())
        .sum::<u64>()
        * 1024
}

/// Whether the sources have a package of exactly this name, from the output of
/// `apt-cache policy`.
pub fn has_candidate(text: &str, name: &str) -> bool {
    text.lines()
        .skip_while(|l| l.strip_suffix(':') != Some(name))
        .skip(1)
        .take_while(|l| l.starts_with(' '))
        .find_map(|l| l.trim().strip_prefix("Candidate: "))
        .is_some_and(|version| version != "(none)")
}

/// Percent from a line of `APT::Status-Fd`. Downloading is the first half,
/// installing the second.
pub fn progress(line: &str) -> Option<u8> {
    let mut parts = line.split(':');
    let half = match parts.next()? {
        "dlstatus" => 0.0,
        "pmstatus" => 50.0,
        _ => return None,
    };
    // The name of a package may contain a colon, the percentage is the first
    // number with a point.
    let percent = parts.skip(1).find_map(|p| {
        p.contains('.')
            .then(|| p.parse::<f32>().ok())
            .flatten()
            .filter(|v| (0.0..=100.0).contains(v))
    })?;
    Some((half + percent / 2.0) as u8)
}

/// Names of the installed packages, from `/var/lib/dpkg/status`.
pub fn installed_packages(status: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut name = None;
    for line in status.lines() {
        if let Some(value) = line.strip_prefix("Package: ") {
            name = Some(value);
        } else if line == "Status: install ok installed" {
            found.extend(name.map(str::to_owned));
        }
    }
    found
}

/// Packages dpkg has begun with and not finished, for example because the deck
/// was switched off in the middle.
pub fn unfinished(status: &str) -> Vec<String> {
    status
        .split("\n\n")
        .filter(|part| {
            let mut words = field(part, "Status").unwrap_or_default().split(' ');
            let (_, flag, state) = (words.next(), words.next(), words.next());
            flag == Some("reinstreq")
                || matches!(
                    state,
                    Some(
                        "half-installed"
                            | "half-configured"
                            | "unpacked"
                            | "triggers-awaited"
                            | "triggers-pending"
                    )
                )
        })
        .filter_map(|part| Some(field(part, "Package")?.to_owned()))
        .collect()
}

/// Begins an error that goes away once the packages are repaired. The
/// interface looks for it.
pub const DISORDER: &str = "packages are left unfinished";

/// What apt has to say about a failure, in one line. The newer versions end
/// with an explanation for developers, which helps nobody.
pub fn trouble(out: &str, err: &str) -> String {
    let unmet = unmet(out);
    if ["--fix-broken install", "dpkg --configure -a"]
        .iter()
        .any(|hint| err.contains(hint))
    {
        return match unmet.as_slice() {
            [] => DISORDER.to_owned(),
            some => format!("{DISORDER}: {}", some.join("; ")),
        };
    }
    let mut message = err
        .lines()
        .rev()
        .filter_map(|l| l.strip_prefix("E: "))
        .find(|l| !l.contains("--solver"))
        .or_else(|| {
            err.lines()
                .rev()
                .map(str::trim)
                // What systemd-inhibit says about the command says nothing.
                .find(|l| {
                    !l.is_empty()
                        && !l.starts_with("E: ")
                        && !l.contains(" failed with exit status ")
                })
        })
        .unwrap_or("apt does not say why")
        .trim_start_matches("error: ")
        .to_owned();
    // dpkg names those it could not finish at the end.
    let stuck: Vec<&str> = err
        .lines()
        .skip_while(|l| !l.starts_with("Errors were encountered while processing"))
        .skip(1)
        .take_while(|l| l.starts_with(' '))
        .map(str::trim)
        .collect();
    let details = if unmet.is_empty() {
        stuck.join(", ")
    } else {
        unmet.join("; ")
    };
    if !details.is_empty() {
        message = format!("{}: {details}", message.trim_end_matches(['.', ':']));
    }
    message
}

/// The first few packages apt cannot please, such as "foo needs bar".
fn unmet(out: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut name = "";
    for line in out
        .lines()
        .skip_while(|l| !l.ends_with("have unmet dependencies:"))
        .skip(1)
        .take_while(|l| l.starts_with(' '))
    {
        // " foo : Depends: bar (>= 2) but it is not going to be installed",
        // and further lines of the same package begin with the colon's place.
        let rest = match line.split_once(" : ") {
            Some((left, rest)) => {
                name = left.trim();
                rest
            }
            None => line,
        };
        let wanted = rest.trim().split_once(": ").map_or(rest, |(_, w)| w);
        let wanted = wanted.split(" but ").next().unwrap_or(wanted).trim();
        found.push(format!("{name} → {wanted}"));
        if found.len() == 3 {
            break;
        }
    }
    found
}

/// Packages that were removed, but whose settings are still there.
pub fn left_settings(status: &str) -> Vec<String> {
    status
        .split("\n\n")
        .filter(|part| part.contains("\nStatus: deinstall ok config-files\n"))
        .filter_map(|part| Some(field(part, "Package")?.to_owned()))
        .collect()
}

fn paragraphs<'a>(
    status: &'a str,
    names: &'a [String],
) -> impl Iterator<Item = (&'a String, &'a str)> {
    status.split("\n\n").filter_map(|part| {
        let name = field(part, "Package")?;
        Some((names.iter().find(|n| *n == name)?, part))
    })
}

fn field<'a>(paragraph: &'a str, key: &str) -> Option<&'a str> {
    paragraph
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(": "))
}

/// Versions of installed packages from the status file of dpkg.
pub fn versions(status: &str, names: &[String]) -> Versions {
    paragraphs(status, names)
        .filter_map(|(name, part)| Some((name.clone(), field(part, "Version")?.to_owned())))
        .collect()
}

/// Space these packages take, from the status file of dpkg.
pub fn installed_kilobytes(status: &str, names: &[String]) -> u64 {
    paragraphs(status, names)
        .filter_map(|(_, part)| field(part, "Installed-Size")?.parse::<u64>().ok())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_says_why_itself() {
        let err = "error: Nothing matches org.example.Nothing in remote flathub\nflatpak failed with exit status 1.\n";
        assert_eq!(
            trouble("", err),
            "Nothing matches org.example.Nothing in remote flathub"
        );
    }

    #[test]
    fn only_the_exact_name_counts() {
        let answer = "fonts-gfs-theokritos:\n  Installed: (none)\n  Candidate: 1.1-6\n  Version table:\n     1.1-6 500\n\
            krita:\n  Installed: (none)\n  Candidate: 1:5.2.9\n\
            www-browser:\n  Installed: (none)\n  Candidate: (none)\n";
        assert!(has_candidate(answer, "krita"));
        assert!(!has_candidate(answer, "krit."));
        assert!(!has_candidate(answer, "www-browser"));
        assert!(!has_candidate("", "krita"));
    }

    #[test]
    fn adds_up_what_packages_take() {
        let answer = "Package: a\nInstalled-Size: 100\nSize: 7\n\nPackage: b\nInstalled-Size: 24\n";
        assert_eq!(unpacked_size(answer), 124 * 1024);
    }

    #[test]
    fn finds_what_dpkg_has_not_finished() {
        let status = "Package: bash\nStatus: install ok installed\nVersion: 5\n\n\
            Package: man-db\nStatus: install ok half-configured\nVersion: 2\n\n\
            Package: old\nStatus: deinstall ok config-files\nVersion: 1\n\n\
            Package: torn\nStatus: install reinstreq half-installed\nVersion: 1\n\n\
            Package: libc-bin\nStatus: install ok triggers-pending\nVersion: 2\n";
        assert_eq!(unfinished(status), ["man-db", "torn", "libc-bin"]);
        assert!(unfinished("").is_empty());
    }

    #[test]
    fn explains_what_apt_complains_about() {
        let out = "Reading package lists...\nThe following packages have unmet dependencies:\n \
            foo : Depends: bar (>= 2) but it is not going to be installed\n       \
            Recommends: baz but it is not installable\n";
        let broken = "E: Unmet dependencies. Try 'apt --fix-broken install' with no packages (or specify a solution).\n\
            E: The following information from --solver 3.0 may provide additional context:\n   \
            Unable to satisfy dependencies. Reached two conflicting decisions:\n";
        assert_eq!(
            trouble(out, broken),
            format!("{DISORDER}: foo → bar (>= 2); foo → baz")
        );
        assert_eq!(
            trouble(
                "",
                "E: dpkg was interrupted, you must manually run 'dpkg --configure -a' to correct the problem.\n"
            ),
            DISORDER
        );
        let held = "E: Unable to correct problems, you have held broken packages.\n\
            E: The following information from --solver 3.0 may provide additional context:\n   1. x\n";
        assert_eq!(
            trouble(out, held),
            "Unable to correct problems, you have held broken packages: foo → bar (>= 2); foo → baz"
        );
        assert_eq!(
            trouble(
                "",
                "Errors were encountered while processing:\n man-db\n dbus\nE: Sub-process /usr/bin/dpkg returned an error code (1)\n"
            ),
            "Sub-process /usr/bin/dpkg returned an error code (1): man-db, dbus"
        );
        assert_eq!(trouble("", "error: no remote\n"), "no remote");
        assert_eq!(trouble("", ""), "apt does not say why");
    }

    #[test]
    fn the_catalogue_is_consistent() {
        let mut ids = HashSet::new();
        for app in APPS {
            assert!(ids.insert(app.id), "{} is there twice", app.id);
            let plain = |s: &str| {
                !s.is_empty()
                    && !s.starts_with('-')
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-+._".contains(c))
            };
            assert!(plain(app.id));
            assert!(app.de.len() < 45 && app.en.len() < 45, "{}", app.id);
            match app.origin {
                Apt(packages) => assert!(packages.iter().all(|p| plain(p))),
                Flatpak(id) => assert!(plain(id) && id.split('.').count() >= 3),
                Repository {
                    package,
                    key_url,
                    fingerprint,
                    source,
                } => {
                    assert!(plain(package) && key_url.starts_with("https://"));
                    assert!(fingerprint.len() == 40);
                    assert!(source.contains(&format!("signed-by={}", keyring(package))));
                }
                Download { package, url } => {
                    assert!(plain(package) && url.starts_with("https://"));
                }
                Release {
                    package,
                    project,
                    archive,
                } => {
                    assert!(plain(package) && package.contains('-'));
                    assert!(project.split('/').all(plain) && archive.ends_with("_arm64.tar"));
                }
                Entry {
                    packages,
                    file,
                    text,
                } => {
                    assert!(packages.iter().all(|p| plain(p)) && plain(file));
                    assert!(text.starts_with("[Desktop Entry]\nType=Application\nName="));
                    assert!(text.contains("\nExec=pideckctl ") && !text.contains("\n "));
                }
            }
        }
        assert!(find("ppsspp").is_some() && find("nonsense").is_none());
    }

    /// Needs the package lists of Debian 13, so only the build server runs it.
    #[test]
    #[ignore = "needs Debian 13"]
    fn debian_has_every_package() {
        const RASPBERRY_ONLY: &[&str] = &["code"];
        let mut missing = Vec::new();
        for app in APPS {
            let (Apt(packages) | Entry { packages, .. }) = app.origin else {
                continue;
            };
            for package in packages.iter().filter(|p| !RASPBERRY_ONLY.contains(p)) {
                let found = std::process::Command::new("apt-cache")
                    .args(["show", package])
                    .output();
                if !found.unwrap().status.success() {
                    missing.push(*package);
                }
            }
        }
        assert!(missing.is_empty(), "not in Debian: {missing:?}");
    }

    #[test]
    fn takes_only_the_archive_that_fits() {
        const PROJECT: &str = "AndreRH/hangover";
        const ENDING: &str = "_debian13_trixie_arm64.tar";
        let sum = "ab".repeat(32);
        let answer = |url: &str, digest: &str| {
            format!(
                r#"{{"tag_name":"hangover-11.16","assets":[
                    {{"name":"hangover_11.16_debian12_bookworm_arm64.tar","size":1,"digest":"sha256:{sum}",
                      "browser_download_url":"https://github.com/{PROJECT}/releases/download/x/other.tar"}},
                    {{"name":"hangover_11.16{ENDING}","size":270000000,"digest":{digest},"browser_download_url":"{url}"}}]}}"#
            )
        };
        let good = format!("https://github.com/{PROJECT}/releases/download/hangover-11.16/a.tar");
        let found = archive_of(
            &answer(&good, &format!("\"sha256:{sum}\"")),
            PROJECT,
            ENDING,
        );
        assert_eq!(
            found,
            Some(Archive {
                url: good.clone(),
                sha256: sum.clone(),
                size: 270_000_000
            })
        );
        for (url, digest) in [
            (&*good, "null"),
            (&*good, "\"sha256:12\""),
            ("https://example.org/a.tar", &*format!("\"sha256:{sum}\"")),
        ] {
            assert_eq!(archive_of(&answer(url, digest), PROJECT, ENDING), None);
        }
        assert_eq!(archive_of("{}", PROJECT, ENDING), None);
    }

    #[test]
    fn takes_only_packages_of_the_family() {
        let listing = "./\n./hangover-wine_11.16~trixie_arm64.deb\nhangover-libarm64ecfex_11.16_arm64.deb\n\
            hangover-wine-dbgsym_11.16_arm64.deb\nREADME.md\nother_1_arm64.deb\n";
        assert_eq!(
            packages_in(listing, "hangover-").unwrap(),
            [
                "./hangover-wine_11.16~trixie_arm64.deb",
                "hangover-libarm64ecfex_11.16_arm64.deb"
            ]
        );
        for bad in [
            "../hangover-a.deb\n",
            "/etc/hangover-a.deb\n",
            "hangover-a b.deb\n",
            "-hangover.deb\n",
            "README\n",
        ] {
            assert_eq!(packages_in(bad, "hangover-"), None, "{bad}");
        }
    }

    #[test]
    fn reads_what_apt_would_do() {
        let plan = Plan::parse(
            "NOTE: This is only a simulation!\n\
             Remv old-thing [1.0]\n\
             Inst libfoo1 (2.1-1 Debian:13.2/stable [arm64])\n\
             Inst bar [1.0-1] (1.0-2 Debian:13.2/stable [arm64])\n\
             Inst foo (2.1-1 Debian:13.2/stable [arm64]) []\n\
             Conf libfoo1 (2.1-1 Debian:13.2/stable [arm64])\n",
        );
        assert_eq!(plan.install, ["libfoo1", "foo"]);
        assert_eq!(plan.upgrade, ["bar"]);
        assert_eq!(plan.remove, ["old-thing"]);
        assert_eq!(plan.collateral(&["foo".into()]), ["old-thing"]);
        assert!(plan.collateral(&["old-thing".into()]).is_empty());
    }

    #[test]
    fn reads_what_flatpak_would_update() {
        let found = flatpak_updates(
            "org.ppsspp.PPSSPP\t1.20\t25.3\u{a0}MB\norg.kde.Platform\t\t1.1 GB\nLooking for updates…\n\n",
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].version, "1.20");
        assert_eq!(found[0].download, 25_300_000);
        assert_eq!(found[1].version, "?");
        assert_eq!(found[1].download, 1_100_000_000);
        assert_eq!(flatpak_name("org.ppsspp.PPSSPP"), "PPSSPP");
        assert_eq!(flatpak_name("org.kde.Platform"), "org.kde.Platform");
        assert_eq!(bytes("nothing"), 0);
    }

    #[test]
    fn notes_the_versions_of_an_upgrade() {
        let (before, after) = upgrade_versions(
            "Inst bash [5.2-1] (5.2-2 Debian:13.3/stable [arm64])\n\
             Inst linux-image-new (6.18-1 Debian [arm64])\nConf bash (5.2-2 Debian)\n",
        );
        assert_eq!(before.len(), 1);
        assert_eq!((&*before["bash"], &*after["bash"]), ("5.2-1", "5.2-2"));
        assert_eq!(after["linux-image-new"], "6.18-1");
    }

    #[test]
    fn adds_up_the_download() {
        let text = "Reading package lists...\n\
            'http://deb.debian.org/debian/pool/main/f/foo_1_arm64.deb' foo_1_arm64.deb 1000 SHA256:ab\n\
            'http://deb.debian.org/debian/pool/main/b/bar_1_arm64.deb' bar_1_arm64.deb 234 SHA256:cd\n";
        assert_eq!(download_size(text), 1234);
    }

    #[test]
    fn reads_the_progress() {
        assert_eq!(
            progress("dlstatus:1:50.0000:Retrieving file 1 of 2"),
            Some(25)
        );
        assert_eq!(progress("pmstatus:foo:amd64:40.5:Installing foo"), Some(70));
        assert_eq!(progress("pmstatus:dpkg-exec:0.0:Running dpkg"), Some(50));
        assert_eq!(progress("Setting up foo (1.0) ..."), None);
        assert_eq!(progress("pmerror:foo:12.0:broken"), None);
    }

    #[test]
    fn knows_versions_and_sizes() {
        let status = "Package: a\nStatus: install ok installed\nInstalled-Size: 12\nVersion: 1.2-3\n\nPackage: b\nInstalled-Size: 30\nVersion: 2\n";
        let names = ["a".to_owned()];
        assert_eq!(versions(status, &names)["a"], "1.2-3");
        assert_eq!(installed_kilobytes(status, &names), 12);
        assert_eq!(installed_kilobytes(status, &["a".into(), "b".into()]), 42);
    }

    #[test]
    fn finds_installed_packages() {
        let status = "Package: foo\nStatus: install ok installed\nVersion: 1\n\n\
            Package: gone\nStatus: deinstall ok config-files\n\n\
            Package: bar\nStatus: install ok installed\n";
        let found = installed_packages(status);
        assert!(found.contains("foo") && found.contains("bar"));
        assert_eq!(found.len(), 2);
    }
}
