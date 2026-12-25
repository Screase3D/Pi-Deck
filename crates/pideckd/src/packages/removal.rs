//! Removes programs beyond the catalogue and brings them back.

use std::path::Path;

use pideck_core::catalog;
use pideck_core::programs::{self, Bundle, Item, Kind, Package, Pick, Why};
use pideck_core::setting::Source;
use serde::Serialize;

use super::{
    DPKG_STATUS, Outcome, Packages, Phase, apt, blocking, installed_size, lock_list, plan_install,
    refresh_lists, run, simulate, size_of,
};
use crate::service::ApiError;

const DPKG_INFO: &str = "/var/lib/dpkg/info";
const APPLICATIONS: &str = "/usr/share/applications";
const MARKS: &str = "/var/lib/apt/extended_states";
const FLATPAKS: &str = "/var/lib/flatpak";

/// What removing some programs means, shown before the user agrees.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Removal {
    /// Programs nobody has picked, but which do not work without the others.
    pub also: Vec<String>,
    pub packages: Vec<String>,
    /// Bytes.
    pub frees: u64,
    /// It does not work because these have to stay.
    pub blocked: Vec<String>,
}

struct Planned {
    bundle: Bundle,
    removal: Removal,
}

/// What dpkg and apt know, read once.
struct System {
    packages: Vec<Package>,
    marks: String,
    german: bool,
}

impl System {
    fn read() -> Outcome<Self> {
        let status = std::fs::read_to_string(DPKG_STATUS).map_err(|e| e.to_string())?;
        Ok(Self {
            packages: programs::read_packages(&status),
            marks: std::fs::read_to_string(MARKS).unwrap_or_default(),
            german: system_language() == "de",
        })
    }

    /// As the menu calls it.
    fn name_of(&self, package: &str) -> String {
        let entry = programs::entries_of(Path::new(DPKG_INFO), package, Path::new(APPLICATIONS))
            .into_iter()
            .next();
        match entry {
            Some(entry) if self.german => entry.name_de,
            Some(entry) => entry.name,
            None => package.to_owned(),
        }
    }
}

fn system_language() -> String {
    let locale = std::fs::read_to_string("/etc/default/locale").unwrap_or_default();
    programs::language(&locale).to_owned()
}

/// With `back` this takes back an installation: what Pi-Deck likes to have may
/// go then, it was not there before.
fn plan(ids: &[String], back: bool, cache: &Path) -> Outcome<Planned> {
    let system = System::read()?;
    let stays = programs::needed(&system.packages);
    let there = |name: &str| system.packages.iter().any(|p| p.name == name);
    let mut asked: Vec<String> = Vec::new();
    let mut names = Vec::new();
    let mut frees = 0;
    for id in ids {
        match Pick::parse(id).map_err(|e| e.to_string())? {
            Pick::Package(name) if there(name) => {
                asked.push(name.to_owned());
                names.push(system.name_of(name));
            }
            Pick::Package(name) => return Err(format!("{name} is not installed")),
            Pick::Flatpak(id) => {
                let home = Path::new(FLATPAKS);
                let item = programs::flatpaks(home, size_of)
                    .into_iter()
                    .find(|item| item.id.ends_with(&format!(":{id}")))
                    .ok_or_else(|| format!("{id} is not installed"))?;
                frees += item.size;
                names.push(if system.german {
                    item.name_de
                } else {
                    item.name
                });
            }
            Pick::Group(group) => {
                let members: Vec<String> = group
                    .members(&system.packages, &system_language())
                    .into_iter()
                    .map(|p| p.name.clone())
                    .filter(|name| !stays.contains(name.as_str()))
                    .collect();
                if members.is_empty() {
                    return Err(format!("nothing of {} is installed", group.id));
                }
                match group.name {
                    Some((de, en)) => names.push(if system.german { de } else { en }.to_owned()),
                    None => names.extend(members.iter().map(|m| system.name_of(m))),
                }
                asked.extend(members);
            }
        }
    }
    asked.sort_unstable();
    asked.dedup();
    names.dedup();

    let mut planned = Planned {
        bundle: Bundle {
            ids: ids.to_vec(),
            names,
            ..Bundle::default()
        },
        removal: Removal::default(),
    };
    if !asked.is_empty() {
        decide(&system, &asked, back, cache, &mut planned)?;
    }
    planned.removal.packages = planned.bundle.packages.clone();
    planned.removal.frees = frees + installed_size(&planned.bundle.packages);
    Ok(planned)
}

/// Asks apt what would go along, and sees to it that nothing goes later just
/// because the list it belonged to is gone.
fn decide(
    system: &System,
    asked: &[String],
    back: bool,
    cache: &Path,
    planned: &mut Planned,
) -> Outcome<()> {
    let packages = &system.packages;
    let auto = programs::read_auto(&system.marks);
    let mut stays = programs::keep(packages);
    if back {
        stays.retain(|name| !asked.iter().any(|a| a.as_str() == &**name));
    }
    let words: Vec<&str> = asked.iter().map(String::as_str).collect();

    let first = simulate(&[], "remove", &words)?.remove;
    let blocked: Vec<String> = first
        .iter()
        .filter(|name| stays.contains(name.as_str()))
        .cloned()
        .collect();
    if !blocked.is_empty() {
        planned.removal.blocked = blocked;
        return Ok(());
    }
    planned.removal.also = first
        .iter()
        .filter(|name| !asked.contains(name))
        .filter(|name| packages.iter().any(|p| p.name == **name && !p.list))
        .map(|name| system.name_of(name))
        .collect();

    // Leftovers of others are none of our business.
    let spare = simulate(&[], "autoremove", &[])?.remove;
    let mut kept = programs::orphaned_members(packages, &auto, &first);
    let mut going = first.clone();
    let marks = cache.join("marks");
    let option = format!("Dir::State::extended_states={}", marks.display());
    // What stays may want others to stay, so this takes a few rounds.
    for _ in 0..5 {
        std::fs::write(&marks, programs::mark_wanted(&system.marks, &kept))
            .map_err(|e| format!("{}: {e}", marks.display()))?;
        let mut found = simulate(&["--autoremove", "-o", &option], "remove", &words)?.remove;
        found.retain(|name| first.contains(name) || !spare.contains(name));
        let mut more = programs::orphaned_members(packages, &auto, &found);
        more.extend(
            found
                .iter()
                .filter(|name| stays.contains(name.as_str()))
                .cloned(),
        );
        more.retain(|name| !kept.contains(name));
        if more.is_empty() {
            going = found;
            break;
        }
        kept.extend(more);
    }
    let _ = std::fs::remove_file(&marks);
    let words: Vec<&str> = going.iter().map(String::as_str).collect();
    if !simulate(&[], "remove", &words)?
        .collateral(&going)
        .is_empty()
    {
        going = first;
    }
    kept.sort_unstable();
    planned.bundle.auto = going
        .iter()
        .filter(|name| auto.contains(*name))
        .cloned()
        .collect();
    planned.bundle.packages = going;
    planned.bundle.kept = kept;
    Ok(())
}

fn flatpaks_of(bundle: &Bundle) -> Vec<&str> {
    bundle
        .ids
        .iter()
        .filter_map(|id| match Pick::parse(id) {
            Ok(Pick::Flatpak(id)) => Some(id),
            _ => None,
        })
        .collect()
}

/// Marks packages for apt. Without any there is nothing to do.
fn mark(how: &str, names: &[&str]) -> Outcome<()> {
    if names.is_empty() {
        return Ok(());
    }
    let mut command = vec!["apt-mark", how, "--"];
    command.extend(names);
    run(&command, &|_| {})
}

fn take_away(bundle: &Bundle, report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    if !bundle.packages.is_empty() {
        mark("manual", &words(&bundle.kept))?;
        if let Err(e) = apt("remove", &words(&bundle.packages), report) {
            // apt has already forgotten who had asked for them.
            let status = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
            let there = catalog::installed_packages(&status);
            let mut auto = words(&bundle.auto);
            auto.extend(words(&bundle.kept));
            auto.retain(|name| there.contains(*name));
            if let Err(e) = mark("auto", &auto) {
                tracing::warn!("the marks of apt have changed: {e}");
            }
            return Err(e);
        }
    }
    let flatpaks = flatpaks_of(bundle);
    if !flatpaks.is_empty() {
        report(None);
        uninstall_flatpaks(&flatpaks, report)?;
    }
    Ok(())
}

fn bring_back(bundle: &Bundle, report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    if !bundle.packages.is_empty() {
        refresh_lists(report);
        apt("install", &words(&bundle.packages), report)?;
        let mut auto = words(&bundle.auto);
        auto.extend(words(&bundle.kept));
        mark("auto", &auto)?;
        super::addition::settle(&bundle.packages, report);
    }
    let flatpaks = flatpaks_of(bundle);
    if !flatpaks.is_empty() {
        super::addition::open_flathub(report)?;
        let mut command = vec![
            "flatpak",
            "install",
            "--system",
            "--noninteractive",
            "-y",
            "flathub",
        ];
        command.extend(flatpaks);
        run(&command, report)?;
    }
    Ok(())
}

fn words(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// Saves and settings stay in the home directory. The runtimes nobody needs
/// any more go along, they are larger than most programs.
pub(super) fn uninstall_flatpaks(ids: &[&str], report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    const FLATPAK: [&str; 5] = ["flatpak", "uninstall", "--system", "--noninteractive", "-y"];
    let mut command = FLATPAK.to_vec();
    command.extend(ids);
    run(&command, report)?;
    let mut command = FLATPAK.to_vec();
    command.push("--unused");
    if let Err(e) = run(&command, report) {
        tracing::warn!("the runtimes stay: {e}");
    }
    Ok(())
}

impl Packages {
    /// Everything that could go.
    pub async fn programs(&self) -> Result<Vec<Item>, ApiError> {
        if let Some(list) = &self.0.simulated_programs {
            return Ok(lock_list(list).clone());
        }
        blocking(|| {
            let system = System::read()?;
            let entries =
                programs::entries_by_package(Path::new(DPKG_INFO), Path::new(APPLICATIONS));
            let auto = programs::read_auto(&system.marks);
            let mut items = programs::list(&system.packages, &auto, entries, &system_language());
            items.extend(programs::flatpaks(Path::new(FLATPAKS), size_of));
            Ok(items)
        })
        .await
        .map_err(super::failure)
    }

    pub async fn preview_removal(&self, ids: Vec<String>) -> Result<Removal, ApiError> {
        programs::check_picks(&ids)?;
        if self.0.simulated_programs.is_some() {
            return Ok(self.simulated_plan(&ids)?.removal);
        }
        let cache = self.0.cache.clone();
        blocking(move || Ok(plan(&ids, false, &cache)?.removal))
            .await
            .map_err(super::failure)
    }

    fn simulated_plan(&self, ids: &[String]) -> Result<Planned, ApiError> {
        let list = self.0.simulated_programs.as_ref();
        let list = list.map(|l| lock_list(l).clone()).unwrap_or_default();
        let mut bundle = Bundle {
            ids: ids.to_vec(),
            ..Bundle::default()
        };
        let mut removal = Removal::default();
        for id in ids {
            let item = list
                .iter()
                .find(|item| item.id == *id)
                .ok_or_else(|| ApiError::NotFound(format!("{id} is not installed")))?;
            bundle.names.push(item.name_de.clone());
            removal.frees += item.size;
            match id.strip_prefix("apt:") {
                Some(name) => removal.packages.push(name.to_owned()),
                None => removal.packages.extend(item.members.iter().cloned()),
            }
        }
        if removal.packages.iter().any(|p| p == "simulated-shell") {
            removal.blocked.push("plasma-desktop".into());
        }
        bundle.packages = removal.packages.clone();
        Ok(Planned { bundle, removal })
    }

    /// Removes programs in the background. Returns the journal entry.
    pub async fn uninstall(
        &self,
        ids: Vec<String>,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        programs::check_picks(&ids)?;
        self.claim(Phase::Removing, None)?;
        self.set(|_| {}).await;
        let planned = if self.0.simulated_programs.is_some() {
            self.simulated_plan(&ids).map_err(|e| e.message())
        } else {
            let cache = self.0.cache.clone();
            blocking(move || plan(&ids, undo_of.is_some(), &cache)).await
        };
        let bundle = planned.and_then(|planned| match planned.removal.blocked.as_slice() {
            [] => Ok(planned.bundle),
            blocked => Err(format!("still needed by {}", blocked.join(", "))),
        });
        match bundle {
            Ok(bundle) => self.move_bundle(bundle, source, uid, undo_of).await,
            Err(message) => Err(self.give_up(message).await),
        }
    }

    /// Installs again what `uninstall` has removed.
    pub async fn restore(
        &self,
        bundle: Bundle,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        self.claim(Phase::Installing, None)?;
        self.set(|_| {}).await;
        let bundle = Bundle {
            installed: true,
            ..bundle
        };
        self.move_bundle(bundle, source, uid, undo_of).await
    }

    /// Packages Pi-Deck works with that are not installed.
    pub fn missing_parts(&self) -> Vec<String> {
        if self.0.simulated_programs.is_some() {
            return Vec::new();
        }
        let status = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
        programs::missing_parts(&status)
    }

    /// Installs them. Those the sources of this system do not have are left out.
    pub async fn add_parts(&self, source: Source, uid: Option<u32>) -> Result<i64, ApiError> {
        self.claim(Phase::Installing, None)?;
        self.set(|_| {}).await;
        let this = self.clone();
        let found = blocking(move || {
            let mut names = this.missing_parts();
            names.retain(|name| plan_install(&[name]).is_ok_and(|plan| plan.remove.is_empty()));
            if names.is_empty() {
                Err("the sources of this system do not have them".to_owned())
            } else {
                Ok(names)
            }
        })
        .await;
        match found {
            Ok(names) => {
                let bundle = Bundle {
                    ids: names.iter().map(|name| format!("apt:{name}")).collect(),
                    names: names.clone(),
                    installed: true,
                    packages: names.clone(),
                    // They came with Pi-Deck, and go with it.
                    auto: names,
                    kept: Vec::new(),
                };
                self.move_bundle(bundle, source, uid, None).await
            }
            Err(message) => Err(self.give_up(message).await),
        }
    }

    pub(super) async fn move_bundle(
        &self,
        bundle: Bundle,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        let written = bundle.clone();
        let begun = self
            .0
            .engine
            .with(move |e| e.begin_programs(written, source, uid, undo_of))
            .await;
        let entry = match begun {
            Ok(entry) => entry,
            Err(e) => return Err(self.give_up(e.to_string()).await),
        };
        let this = self.clone();
        self.follow(entry, "programs", async move {
            let simulated = this.0.simulated_programs.is_some();
            let moved = bundle.clone();
            let result = this
                .with_reports(None, move |report| {
                    if bundle.installed {
                        bring_back(&bundle, report)
                    } else {
                        take_away(&bundle, report)
                    }
                })
                .await;
            if simulated {
                this.pretend(&moved);
            }
            result
        });
        Ok(entry)
    }

    fn pretend(&self, bundle: &Bundle) {
        let Some(list) = &self.0.simulated_programs else {
            return;
        };
        let mut list = lock_list(list);
        if bundle.installed {
            let mut back = simulated_programs();
            back.retain(|i| bundle.ids.contains(&i.id));
            for (id, name) in bundle.ids.iter().zip(&bundle.names) {
                if !back.iter().any(|i| i.id == *id) {
                    back.push(simulated(id, Kind::Program, name, "", 87));
                }
            }
            list.extend(back);
        } else {
            list.retain(|item| !bundle.ids.contains(&item.id));
        }
    }
}

fn simulated(id: &str, kind: Kind, name: &str, about: &str, megabytes: u64) -> Item {
    Item {
        id: id.into(),
        kind,
        name: name.into(),
        name_de: name.into(),
        about: about.into(),
        about_de: about.into(),
        icon: String::new(),
        entries: Vec::new(),
        size: megabytes * 1_000_000,
        why: None,
        members: Vec::new(),
    }
}

/// A desktop like the one on the deck.
pub(super) fn simulated_programs() -> Vec<Item> {
    let item = simulated;
    let group = |id: &str, name: &str, why, members: &[&str], megabytes| Item {
        why: Some(why),
        members: members.iter().map(|&m| m.into()).collect(),
        ..item(id, Kind::Group, name, "", megabytes)
    };
    vec![
        group(
            "group:libreoffice",
            "LibreOffice",
            Why::Office,
            &["libreoffice-writer", "libreoffice-calc", "libreoffice-core"],
            412,
        ),
        group(
            "group:kontact",
            "Mail und Kalender von KDE",
            Why::Mail,
            &["kmail", "korganizer", "kaddressbook", "akregator"],
            64,
        ),
        group(
            "group:kdegames",
            "Spiele von KDE",
            Why::Games,
            &["kpat", "kmines", "kmahjongg"],
            38,
        ),
        group(
            "group:printing",
            "Drucken",
            Why::Paper,
            &["cups", "cups-daemon", "print-manager"],
            21,
        ),
        group("group:books", "KHelpCenter", Why::Help, &["khelpcenter"], 9),
        group(
            "group:browsers",
            "Konqueror",
            Why::Double,
            &["konqueror"],
            14,
        ),
        item("apt:gimp", Kind::Program, "GIMP", "Bilder bearbeiten", 96),
        item("apt:kate", Kind::Program, "Kate", "Texteditor", 18),
        item(
            "apt:kdenlive",
            Kind::Program,
            "Kdenlive",
            "Videos schneiden",
            74,
        ),
        item(
            "flatpak:org.example.Paint",
            Kind::Program,
            "Paint",
            "Malprogramm von Flathub",
            31,
        ),
        item(
            "apt:simulated-shell",
            Kind::Program,
            "Teil des Desktops",
            "Wird noch gebraucht",
            5,
        ),
        item(
            "apt:nodejs",
            Kind::Package,
            "nodejs",
            "evented I/O for V8 javascript",
            158,
        ),
        item(
            "apt:nginx",
            Kind::Package,
            "nginx",
            "small, powerful, scalable web/proxy server",
            2,
        ),
    ]
}
