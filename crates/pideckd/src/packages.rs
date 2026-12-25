//! Installs and removes the programs of the catalogue, one at a time.

use std::io::{BufRead, BufReader};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use pideck_core::OBJECT_PATH;
use pideck_core::assistant::Rubbish;
use pideck_core::catalog::{self, App, AppState, Origin, Plan};
use pideck_core::programs;
use pideck_core::setting::Source;
use pideck_core::update::sha256_of;
use serde::Serialize;
use zbus::Connection;
use zbus::object_server::SignalEmitter;

use crate::Shared;
use crate::service::{ApiError, AppsApi};

mod addition;
mod removal;
mod repair;
pub use repair::{disorder, finish_begun};

/// The daemon itself may not write to the system, so apt runs in a unit of
/// its own.
const UNIT: &str = "pideck-packages";
const DPKG_STATUS: &str = "/var/lib/dpkg/status";
/// Messages of the system that stay, enough to find out about a trouble.
const LOG_KEPT: u64 = 64 * 1024 * 1024;
/// Older package lists are refreshed first.
const LISTS_AGE: Duration = Duration::from_secs(24 * 3600);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    #[default]
    Idle,
    Installing,
    Removing,
    /// Updates of the system.
    Upgrading,
    /// Finishes what was cut off.
    Repairing,
    Cleaning,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    pub phase: Phase,
    pub app: Option<String>,
    /// Missing as long as the tool does not say.
    pub progress: Option<u8>,
    /// Why the last job failed.
    pub fault: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Listed {
    id: &'static str,
    name: &'static str,
    group: catalog::Group,
    de: &'static str,
    en: &'static str,
    origin: &'static str,
    /// The same as a pick, for what everybody else knows about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pick: Option<String>,
    installed: bool,
    /// Only works with the kernel that has small pages.
    small_pages: bool,
}

/// What installing an app means, shown before the user agrees.
#[derive(Debug, Default, Serialize)]
pub struct Preview {
    #[serde(flatten)]
    plan: Plan,
    download: u64,
    /// What it takes afterwards, zero if nobody has asked.
    disk: u64,
    /// The numbers of Flatpak are only known while it downloads.
    exact: bool,
}

/// What only costs space, in bytes.
#[derive(Debug, Default, Serialize)]
pub struct Leftovers {
    downloads: u64,
    log: u64,
    orphans: u64,
    /// Which packages nobody needs any more.
    names: Vec<String>,
    /// Packages that are gone, but have left their settings.
    settings: Vec<String>,
}

struct Inner {
    engine: Shared,
    cache: PathBuf,
    /// Pretended state of the simulation.
    simulated: Option<Mutex<Vec<&'static str>>>,
    simulated_programs: Option<Mutex<Vec<programs::Item>>>,
    status: Mutex<Status>,
    connection: OnceLock<Connection>,
}

#[derive(Clone)]
pub struct Packages(Arc<Inner>);

type Outcome<T> = Result<T, String>;

impl Packages {
    pub fn new(engine: Shared, cache: PathBuf, simulated: bool) -> Self {
        Self(Arc::new(Inner {
            engine,
            cache,
            simulated: simulated.then(|| Mutex::new(vec!["chromium", "vlc", "btop"])),
            simulated_programs: simulated.then(|| Mutex::new(removal::simulated_programs())),
            status: Mutex::default(),
            connection: OnceLock::new(),
        }))
    }

    pub fn announce_on(&self, connection: Connection) {
        let _ = self.0.connection.set(connection);
    }

    fn lock(&self) -> MutexGuard<'_, Status> {
        self.0.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn status(&self) -> Status {
        self.lock().clone()
    }

    /// The deck should not be switched off now.
    pub fn busy(&self) -> bool {
        self.lock().phase != Phase::Idle
    }

    /// Before anything that restarts the deck.
    pub fn may_restart(&self) -> Result<(), ApiError> {
        if self.busy() {
            return Err(ApiError::Busy("programs are being installed".into()));
        }
        Ok(())
    }

    async fn set(&self, change: impl FnOnce(&mut Status)) {
        let text = {
            let mut status = self.lock();
            change(&mut status);
            serde_json::to_string(&*status).unwrap_or_default()
        };
        let Some(connection) = self.0.connection.get() else {
            return;
        };
        let announce = async {
            let emitter = SignalEmitter::new(connection, OBJECT_PATH)?;
            AppsApi::status_changed(&emitter, &text).await
        };
        if let Err(e) = announce.await {
            tracing::warn!("cannot announce the progress: {e}");
        }
    }

    pub async fn list(&self) -> Vec<Listed> {
        let this = self.clone();
        blocking(move || {
            let packages = std::fs::read_to_string(DPKG_STATUS)
                .map(|text| catalog::installed_packages(&text))
                .unwrap_or_default();
            Ok(catalog::APPS
                .iter()
                .map(|app| Listed {
                    id: app.id,
                    name: app.name,
                    group: app.group,
                    de: app.de,
                    en: app.en,
                    origin: match app.origin {
                        Origin::Apt(_) => "debian",
                        Origin::Flatpak(_) => "flathub",
                        Origin::Repository { .. } | Origin::Download { .. } => "download",
                        Origin::Release { .. } => "github",
                        Origin::Entry { .. } => "home",
                    },
                    pick: match app.origin {
                        Origin::Apt(names) => names.first().map(|name| format!("apt:{name}")),
                        Origin::Flatpak(id) => Some(format!("flatpak:{id}")),
                        _ => None,
                    },
                    small_pages: catalog::needs_small_pages(app.id),
                    installed: match &this.0.simulated {
                        Some(list) => list
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .contains(&app.id),
                        None => match app.origin {
                            Origin::Apt(names) => names.iter().all(|n| packages.contains(*n)),
                            Origin::Repository { package, .. }
                            | Origin::Download { package, .. }
                            | Origin::Release { package, .. } => packages.contains(package),
                            Origin::Entry { file, .. } => entry_file(file).exists(),
                            Origin::Flatpak(id) => {
                                Path::new("/var/lib/flatpak/app").join(id).exists()
                            }
                        },
                    },
                })
                .collect())
        })
        .await
        .unwrap_or_default()
    }

    /// For an app of the catalogue, or for anything `programs::check_wish`
    /// accepts.
    pub async fn preview(&self, id: &str) -> Result<Preview, ApiError> {
        if id.contains(':') {
            return self.preview_pick(id).await;
        }
        let app = known(id)?;
        if self.0.simulated.is_some() {
            return Ok(Preview {
                plan: Plan {
                    install: (0..12).map(|n| format!("simulated-{n}")).collect(),
                    ..Plan::default()
                },
                download: 48_000_000,
                disk: 0,
                exact: matches!(app.origin, Origin::Apt(_)),
            });
        }
        blocking(move || {
            let packages: Vec<&str> = match app.origin {
                Origin::Apt(names)
                | Origin::Entry {
                    packages: names, ..
                } => names.to_vec(),
                Origin::Flatpak(_) if !Path::new("/usr/bin/flatpak").exists() => vec!["flatpak"],
                _ => return Ok(Preview::default()),
            };
            Ok(Preview {
                plan: plan_install(&packages)?,
                download: catalog::download_size(&ask_apt(&["--print-uris", "-qq"], &packages)?),
                disk: 0,
                exact: matches!(app.origin, Origin::Apt(_)),
            })
        })
        .await
        .map_err(failure)
    }

    /// Asks the sources for updates of the system.
    pub async fn preview_upgrade(&self) -> Result<Preview, ApiError> {
        if self.0.simulated.is_some() {
            tokio::time::sleep(Duration::from_millis(900)).await;
            return Ok(Preview {
                plan: Plan {
                    upgrade: vec!["bash".into(), "linux-image-rpi-2712".into()],
                    ..Plan::default()
                },
                download: 34_000_000,
                disk: 0,
                exact: true,
            });
        }
        blocking(|| {
            run(&["apt-get", "update", "-qq"], &|_| {})?;
            let mut preview = Preview {
                plan: Plan::parse(&upgrade_text(&["--simulate"])?),
                download: catalog::download_size(&upgrade_text(&["--print-uris", "-qq"])?),
                disk: 0,
                exact: true,
            };
            for update in flatpak_updates() {
                let name = catalog::flatpak_name(&update.id).to_owned();
                // One for every architecture and branch, one name is enough.
                if !preview.plan.upgrade.contains(&name) {
                    preview.plan.upgrade.push(name);
                }
                preview.download += update.download;
            }
            Ok(preview)
        })
        .await
        .map_err(failure)
    }

    /// Updates the system in the background. Returns the journal entry.
    pub async fn upgrade(&self, source: Source, uid: Option<u32>) -> Result<i64, ApiError> {
        self.claim(Phase::Upgrading, None)?;
        self.set(|_| {}).await;
        let begun = async {
            let (before, after) = if self.0.simulated.is_some() {
                let one = |v: &str| catalog::Versions::from([("bash".into(), v.into())]);
                (one("5.2.37-2"), one("5.2.37-3"))
            } else {
                blocking(|| {
                    let (mut before, mut after) =
                        catalog::upgrade_versions(&upgrade_text(&["--simulate"])?);
                    let updates = flatpak_updates();
                    if !updates.is_empty() {
                        let installed = flatpak_versions();
                        for update in updates {
                            if let Some(version) = installed.get(&update.id) {
                                before.insert(update.id.clone(), version.clone());
                            }
                            after.insert(update.id, update.version);
                        }
                    }
                    Ok((before, after))
                })
                .await?
            };
            if after.is_empty() {
                return Err("nothing to update".to_owned());
            }
            let engine = &self.0.engine;
            engine
                .with(move |e| e.begin_upgrade(before, after, source, uid))
                .await
                .map_err(|e| e.to_string())
        };
        match begun.await {
            Ok(entry) => {
                let this = self.clone();
                self.follow(entry, "updates", async move {
                    this.with_reports(None, |report| {
                        let mut command = APT.to_vec();
                        command.extend(["Dpkg::Options::=--force-confold", "--with-new-pkgs"]);
                        command.push("upgrade");
                        run(&command, report)?;
                        if has_flatpaks() {
                            report(None);
                            run(
                                &["flatpak", "update", "--system", "--noninteractive", "-y"],
                                report,
                            )?;
                        }
                        Ok(())
                    })
                    .await
                });
                Ok(entry)
            }
            Err(message) => Err(self.give_up(message).await),
        }
    }

    pub async fn leftovers(&self) -> Result<Leftovers, ApiError> {
        if self.0.simulated.is_some() {
            return Ok(Leftovers {
                downloads: 412_000_000,
                log: 96_000_000,
                orphans: 38_000_000,
                names: vec!["libexample4".into(), "python3-example".into()],
                settings: vec!["example-server".into()],
            });
        }
        blocking(|| {
            let going = simulate(&[], "autoremove", &[])?.remove;
            Ok(Leftovers {
                downloads: size_of(Path::new("/var/cache/apt/archives")),
                log: size_of(Path::new("/var/log/journal")).saturating_sub(LOG_KEPT),
                orphans: installed_size(&going),
                names: going,
                settings: left_settings(),
            })
        })
        .await
        .map_err(failure)
    }

    /// Returns a journal entry if packages of the system go.
    pub async fn clean(
        &self,
        what: Rubbish,
        source: Source,
        uid: Option<u32>,
    ) -> Result<Option<i64>, ApiError> {
        self.claim(Phase::Cleaning, None)?;
        self.set(|_| {}).await;
        if what == Rubbish::Orphans {
            let begun = async {
                let before = if self.0.simulated.is_some() {
                    catalog::Versions::from([("libexample4".into(), "1.0".into())])
                } else {
                    blocking(|| {
                        let going = simulate(&[], "autoremove", &[])?.remove;
                        let status =
                            std::fs::read_to_string(DPKG_STATUS).map_err(|e| e.to_string())?;
                        Ok(catalog::versions(&status, &going))
                    })
                    .await?
                };
                if before.is_empty() {
                    return Err("nothing to remove".to_owned());
                }
                let engine = &self.0.engine;
                let after = catalog::Versions::new();
                engine
                    .with(move |e| e.begin_upgrade(before, after, source, uid))
                    .await
                    .map_err(|e| e.to_string())
            };
            return match begun.await {
                Ok(entry) => {
                    let this = self.clone();
                    self.follow(entry, "leftovers", async move {
                        this.with_reports(None, |report| {
                            let mut command = APT.to_vec();
                            command.extend(["Dpkg::Options::=--force-confold", "autoremove"]);
                            run(&command, report)
                        })
                        .await
                    });
                    Ok(Some(entry))
                }
                Err(message) => Err(self.give_up(message).await),
            };
        }
        let outcome = if self.0.simulated.is_some() {
            tokio::time::sleep(Duration::from_millis(600)).await;
            Ok(())
        } else {
            tracing::info!("making room: {what:?}");
            blocking(move || match what {
                Rubbish::Settings => {
                    let names = left_settings();
                    if names.is_empty() {
                        return Ok(());
                    }
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    apt("purge", &names, &|_| {})
                }
                Rubbish::Log => {
                    let keep = format!("--vacuum-size={LOG_KEPT}");
                    run(&["journalctl", "--quiet", "--rotate", &keep], &|_| {})
                }
                _ => run(&["apt-get", "clean"], &|_| {}),
            })
            .await
        };
        match outcome {
            Ok(()) => {
                self.set(|s| s.phase = Phase::Idle).await;
                Ok(None)
            }
            Err(message) => Err(self.give_up(message).await),
        }
    }

    async fn give_up(&self, message: String) -> ApiError {
        self.set(|s| {
            s.phase = Phase::Idle;
            s.fault = Some(message.clone());
        })
        .await;
        failure(message)
    }

    fn claim(&self, phase: Phase, app: Option<&str>) -> Result<(), ApiError> {
        let mut status = self.lock();
        if status.phase != Phase::Idle {
            return Err(ApiError::Busy(format!(
                "{} is still being worked on",
                status.app.as_deref().unwrap_or("another program")
            )));
        }
        *status = Status {
            phase,
            app: app.map(Into::into),
            progress: None,
            fault: None,
        };
        Ok(())
    }

    /// Installs or removes an app in the background. Returns the journal entry.
    pub async fn change(
        &self,
        id: &str,
        installed: bool,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        if installed && id.contains(':') {
            return self.add(id, source, uid).await;
        }
        let app = known(id)?;
        self.claim(
            if installed {
                Phase::Installing
            } else {
                Phase::Removing
            },
            Some(app.id),
        )?;
        self.set(|_| {}).await;
        match self.prepare(app, installed, source, uid, undo_of).await {
            Ok(entry) => Ok(entry),
            Err(message) => Err(self.give_up(message).await),
        }
    }

    async fn prepare(
        &self,
        app: &'static App,
        installed: bool,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Outcome<i64> {
        let recorded = self
            .0
            .engine
            .with(move |e| e.packages_of(app.id))
            .await
            .unwrap_or_default();
        let simulated = self.0.simulated.is_some();
        let packages = if simulated {
            Vec::new()
        } else {
            blocking(move || packages_for(app, installed, recorded)).await?
        };
        let state = AppState {
            id: app.id.into(),
            installed,
            packages: packages.clone(),
        };
        let entry = self
            .0
            .engine
            .with(move |e| e.begin_app(state, source, uid, undo_of))
            .await
            .map_err(|e| e.to_string())?;

        let this = self.clone();
        self.follow(entry, app.id, async move {
            let cache = this.0.cache.clone();
            this.with_reports(Some((app.id, installed)), move |report| {
                if installed {
                    install(app, &cache, report)
                } else {
                    remove(app, &packages, report)
                }
            })
            .await
        });
        Ok(entry)
    }

    /// Lets a job run in the background and writes down how it ended.
    fn follow(
        &self,
        entry: i64,
        name: &'static str,
        job: impl Future<Output = Outcome<()>> + Send + 'static,
    ) {
        let this = self.clone();
        tokio::spawn(async move {
            let fault = job.await.err();
            if let Some(message) = &fault {
                tracing::warn!("{name}: {message}");
            }
            let for_journal = fault.clone();
            if let Err(e) = this
                .0
                .engine
                .with(move |e| e.finish_app(entry, for_journal.as_deref()))
                .await
            {
                tracing::error!("cannot write the journal: {e}");
            }
            this.set(|s| {
                s.phase = Phase::Idle;
                s.progress = None;
                s.fault = fault;
            })
            .await;
        });
    }

    /// Runs something that blocks and passes its progress on. The simulation
    /// only pretends, `change` is an app and whether it will be there.
    async fn with_reports(
        &self,
        change: Option<(&'static str, bool)>,
        work: impl FnOnce(&dyn Fn(Option<u8>)) -> Outcome<()> + Send + 'static,
    ) -> Outcome<()> {
        if let Some(list) = &self.0.simulated {
            for progress in (0..=100).step_by(4) {
                self.set(|s| s.progress = Some(progress)).await;
                tokio::time::sleep(Duration::from_millis(110)).await;
            }
            if let Some((id, installed)) = change {
                let mut list = list.lock().unwrap_or_else(PoisonError::into_inner);
                list.retain(|other| *other != id);
                if installed {
                    list.push(id);
                }
            }
            return Ok(());
        }
        let (report, mut steps) = tokio::sync::watch::channel(None);
        let watcher = self.clone();
        let reporter = tokio::spawn(async move {
            while steps.changed().await.is_ok() {
                let percent = *steps.borrow_and_update();
                watcher.set(|s| s.progress = percent).await;
            }
        });
        let result = blocking(move || {
            let report = |percent| {
                let _ = report.send_if_modified(|p| std::mem::replace(p, percent) != percent);
            };
            finish_begun(&report);
            work(&report)
        })
        .await;
        let _ = reporter.await;
        result
    }
}

/// Space a directory takes, without following links.
fn size_of(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(m) if m.is_dir() => size_of(&entry.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Packages that are gone, but have left their settings.
fn left_settings() -> Vec<String> {
    let text = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
    catalog::left_settings(&text)
}

fn lock_list<T>(list: &Mutex<T>) -> MutexGuard<'_, T> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
}

fn installed_size(packages: &[String]) -> u64 {
    let text = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
    catalog::installed_kilobytes(&text, packages) * 1024
}

/// Never removes anything.
fn upgrade_text(options: &[&str]) -> Outcome<String> {
    let output = Command::new("apt-get")
        .env("LC_ALL", "C")
        .args(options)
        .args(["-y", "--with-new-pkgs", "upgrade"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("apt-get: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(trouble(&output))
}

fn has_flatpaks() -> bool {
    Path::new("/usr/bin/flatpak").exists()
        && std::fs::read_dir("/var/lib/flatpak/app").is_ok_and(|mut d| d.next().is_some())
}

/// Asks Flathub. Trouble there does not keep the rest from being updated.
fn flatpak_updates() -> Vec<catalog::FlatpakUpdate> {
    if !has_flatpaks() {
        return Vec::new();
    }
    // Keeps what it learns in a folder the daemon may not write to.
    let text = listen(&[
        "flatpak",
        "remote-ls",
        "--system",
        "--updates",
        "--columns=application,version,download-size",
    ]);
    match text {
        Ok(text) => catalog::flatpak_updates(&text),
        Err(e) => {
            tracing::warn!("no word about updates from flatpak: {e}");
            Vec::new()
        }
    }
}

fn flatpak_versions() -> catalog::Versions {
    let text = listen(&[
        "flatpak",
        "list",
        "--system",
        "--columns=application,version",
    ]);
    text.unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(id, version)| (id.trim().to_owned(), version.trim().to_owned()))
        .collect()
}

/// Runs something that only answers, outside of the walls of the daemon.
fn listen(command: &[&str]) -> Outcome<String> {
    let output = Command::new("systemd-run")
        .env_remove("NOTIFY_SOCKET")
        .args(["--quiet", "--wait", "--pipe", "--collect"])
        .args([
            "--setenv=LC_ALL=C.UTF-8",
            "--property=RuntimeMaxSec=120",
            "--",
        ])
        .args(command)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("systemd-run: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(trouble(&output))
    }
}

/// What a command that did not work has to say.
fn trouble(output: &Output) -> String {
    catalog::trouble(
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
    )
}

/// Keeps apart what a repair helps against.
fn failure(message: String) -> ApiError {
    if message.starts_with(catalog::DISORDER) {
        ApiError::Disorder(message)
    } else {
        ApiError::Failed(message)
    }
}

fn known(id: &str) -> Result<&'static App, ApiError> {
    catalog::find(id).ok_or_else(|| ApiError::NotFound(format!("not in the catalogue: {id}")))
}

async fn blocking<T, F>(work: F) -> Outcome<T>
where
    T: Send + 'static,
    F: FnOnce() -> Outcome<T> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

// --------------------------------------------------------------------- apt

/// Asks apt without changing anything.
fn ask_apt(options: &[&str], packages: &[&str]) -> Outcome<String> {
    let output = Command::new("apt-get")
        .env("LC_ALL", "C")
        .args(options)
        .args(["-y", "install", "--"])
        .args(packages)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("apt-get: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(trouble(&output))
}

fn simulate(options: &[&str], verb: &str, packages: &[&str]) -> Outcome<Plan> {
    let output = Command::new("apt-get")
        .env("LC_ALL", "C")
        .args(["--simulate", "-y"])
        .args(options)
        .args([verb, "--"])
        .args(packages)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("apt-get: {e}"))?;
    if output.status.success() {
        return Ok(Plan::parse(&String::from_utf8_lossy(&output.stdout)));
    }
    Err(trouble(&output))
}

/// On a fresh system there are no package lists yet.
fn plan_install(packages: &[&str]) -> Outcome<Plan> {
    simulate(&[], "install", packages).or_else(|e| {
        if !e.contains("Unable to locate") {
            return Err(e);
        }
        run(&["apt-get", "update", "-qq"], &|_| {})?;
        simulate(&[], "install", packages)
    })
}

/// Packages that will come or go. Refuses to remove anything that is in use by
/// something else.
fn packages_for(app: &App, installed: bool, recorded: Vec<String>) -> Outcome<Vec<String>> {
    if let (Origin::Entry { .. }, false) = (app.origin, installed) {
        return leaving(recorded);
    }
    let family;
    let own: Vec<&str> = match app.origin {
        Origin::Apt(names)
        | Origin::Entry {
            packages: names, ..
        } => names.to_vec(),
        Origin::Repository { package, .. } | Origin::Download { package, .. } => vec![package],
        Origin::Release { package, .. } if installed => vec![package],
        Origin::Release { package, .. } => {
            family = members(family_of(package));
            family.iter().map(String::as_str).collect()
        }
        Origin::Flatpak(_) => return Ok(Vec::new()),
    };
    if installed {
        let (Origin::Apt(_) | Origin::Entry { .. }) = app.origin else {
            return Ok(own.into_iter().map(str::to_owned).collect());
        };
        let plan = plan_install(&own)?;
        if !plan.remove.is_empty() {
            return Err(format!("would remove {}", plan.remove.join(", ")));
        }
        return Ok(plan.install);
    }
    let own_names: Vec<String> = own.iter().map(|&n| n.to_owned()).collect();
    let needed = simulate(&[], "remove", &own)?.collateral(&own_names);
    if !needed.is_empty() {
        return Err(format!("also needed by {}", needed.join(", ")));
    }
    // What came with the app goes too, unless something else needs it by now.
    // Leftovers of other programs are none of our business.
    let mut going = simulate(&["--autoremove"], "remove", &own)?.remove;
    going.retain(|name| own_names.contains(name) || recorded.contains(name));
    let names: Vec<&str> = going.iter().map(String::as_str).collect();
    if simulate(&[], "remove", &names)?
        .collateral(&going)
        .is_empty()
    {
        Ok(going)
    } else {
        Ok(own_names)
    }
}

/// Where entries for programs in the home folder go.
fn entry_file(name: &str) -> PathBuf {
    Path::new("/usr/local/share/applications").join(name)
}

/// `hangover-` for `hangover-wine`.
fn family_of(package: &str) -> &str {
    package
        .find('-')
        .and_then(|end| package.get(..=end))
        .unwrap_or(package)
}

/// Installed packages whose names begin like this.
fn members(family: &str) -> Vec<String> {
    let text = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
    let mut names: Vec<String> = catalog::installed_packages(&text)
        .into_iter()
        .filter(|name| name.starts_with(family))
        .collect();
    names.sort_unstable();
    names
}

/// Those of the packages nothing else needs by now.
fn leaving(recorded: Vec<String>) -> Outcome<Vec<String>> {
    let there = {
        let text = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
        catalog::installed_packages(&text)
    };
    let mut going: Vec<String> = recorded
        .into_iter()
        .filter(|name| there.contains(name))
        .collect();
    // Fewer of them may be needed by more of the others.
    while !going.is_empty() {
        let before = going.len();
        let all = going.clone();
        going.retain(|name| {
            simulate(&[], "remove", &[name]).is_ok_and(|plan| plan.collateral(&all).is_empty())
        });
        if going.len() == before {
            break;
        }
    }
    Ok(going)
}

/// Nobody switches the deck off while dpkg is at work, that would leave
/// packages in the middle.
pub const HELD: [&str; 5] = [
    "systemd-inhibit",
    "--what=shutdown",
    "--mode=block",
    "--who=Pi-Deck",
    "--why=Programs are being installed or removed",
];

/// Runs a command in a unit of its own and passes on its progress.
fn run(command: &[&str], report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    let mut child = Command::new("systemd-run")
        // Only the daemon itself reports to systemd.
        .env_remove("NOTIFY_SOCKET")
        .args(["--quiet", "--wait", "--pipe", "--collect"])
        .arg(format!("--unit={UNIT}"))
        .args([
            "--setenv=DEBIAN_FRONTEND=noninteractive",
            "--setenv=LC_ALL=C.UTF-8",
            "--property=Nice=5",
            "--",
        ])
        .args(HELD)
        .args(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("systemd-run: {e}"))?;
    let errors = child.stderr.take().map(|pipe| {
        std::thread::spawn(move || {
            let mut text = Tail::default();
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                text.add(&line);
            }
            text.0
        })
    });
    let mut text = Tail::default();
    if let Some(pipe) = child.stdout.take() {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            match catalog::progress(&line) {
                Some(percent) => report(Some(percent)),
                None => text.add(&line),
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let errors = errors.and_then(|t| t.join().ok()).unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    Err(catalog::trouble(&text.0, &errors))
}

/// The end of what a command says, in case it goes wrong.
#[derive(Default)]
struct Tail(String);

impl Tail {
    fn add(&mut self, line: &str) {
        const LONG: usize = 64 * 1024;
        if self.0.len() > LONG {
            let half = self.0[..].char_indices().find(|(at, _)| *at >= LONG / 2);
            self.0 = self.0.split_off(half.map_or(0, |(at, _)| at));
        }
        self.0.push_str(line);
        self.0.push('\n');
    }
}

/// apt closes the channel it reports to for everything it starts. If that were
/// the ordinary output, every script of a package that says a word would fail,
/// and the package would stay in the middle. So the reports get a channel of
/// their own that leads to the same place. The text is fixed, what to run comes
/// as arguments.
const ANOTHER_CHANNEL: &str = r#"exec "$@" 3>&1"#;

const APT: [&str; 11] = [
    "sh",
    "-c",
    ANOTHER_CHANNEL,
    "sh",
    "apt-get",
    "-y",
    "-o",
    "APT::Status-Fd=3",
    "-o",
    "Dpkg::Use-Pty=0",
    "-o",
];

fn apt(verb: &str, packages: &[&str], report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    let mut command = APT.to_vec();
    // Files the user has changed stay as they are.
    command.extend(["Dpkg::Options::=--force-confold", verb, "--"]);
    command.extend(packages);
    run(&command, report)
}

fn refresh_lists(report: &dyn Fn(Option<u8>)) {
    let fresh = std::fs::metadata("/var/lib/apt/lists/partial")
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < LISTS_AGE);
    if !fresh {
        // Not fatal, the old lists may still do.
        if let Err(e) = run(&["apt-get", "update", "-qq"], report) {
            tracing::warn!("the package lists could not be refreshed: {e}");
        }
    }
}

fn install(app: &App, cache: &Path, report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    match app.origin {
        Origin::Apt(packages) => {
            refresh_lists(report);
            apt("install", packages, report)
        }
        Origin::Flatpak(id) => {
            addition::open_flathub(report)?;
            run(
                &[
                    "flatpak",
                    "install",
                    "--system",
                    "--noninteractive",
                    "-y",
                    "flathub",
                    id,
                ],
                report,
            )
        }
        Origin::Repository {
            package,
            key_url,
            fingerprint,
            source,
        } => {
            let key = cache.join(format!("{package}.asc"));
            let list = cache.join(format!("{package}.list"));
            let result = fetch(key_url, &key, &|_| {})
                .and_then(|()| check_key(&key, fingerprint, report))
                .and_then(|()| {
                    std::fs::write(&list, format!("{source}\n")).map_err(|e| e.to_string())
                })
                .and_then(|()| {
                    copy_to_system(&key, &catalog::keyring(package), report)?;
                    copy_to_system(&list, &source_list(package), report)?;
                    run(&["apt-get", "update", "-qq"], report)?;
                    apt("install", &[package], report)
                });
            let _ = std::fs::remove_file(&key);
            let _ = std::fs::remove_file(&list);
            result
        }
        Origin::Download { package, url } => {
            let file = cache.join(format!("{package}.deb"));
            fetch(url, &file, report)?;
            let result = check_name(&file, package).and_then(|()| {
                refresh_lists(report);
                apt("install", &[&file.to_string_lossy()], report)
            });
            let _ = std::fs::remove_file(&file);
            result
        }
        Origin::Release {
            package,
            project,
            archive,
        } => {
            let room = cache.join(package);
            let result =
                unpack_release(package, project, archive, &room, report).and_then(|files| {
                    refresh_lists(report);
                    let names: Vec<_> = files.iter().map(|f| f.to_string_lossy()).collect();
                    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
                    apt("install", &names, report)
                });
            let _ = std::fs::remove_dir_all(&room);
            result
        }
        Origin::Entry {
            packages,
            file,
            text,
        } => {
            refresh_lists(report);
            apt("install", packages, report)?;
            let entry = cache.join(file);
            let result = std::fs::write(&entry, text)
                .map_err(|e| e.to_string())
                .and_then(|()| copy_to_system(&entry, &entry_file(file).to_string_lossy(), report));
            let _ = std::fs::remove_file(&entry);
            result
        }
    }
}

/// Fetches the packages of a release and makes sure that they are the ones.
fn unpack_release(
    package: &str,
    project: &str,
    ending: &str,
    room: &Path,
    report: &dyn Fn(Option<u8>),
) -> Outcome<Vec<PathBuf>> {
    let _ = std::fs::remove_dir_all(room);
    std::fs::create_dir_all(room).map_err(|e| format!("{}: {e}", room.display()))?;
    let answer = room.join("release.json");
    let address = format!("https://api.github.com/repos/{project}/releases/latest");
    fetch(&address, &answer, &|_| {})?;
    let text = std::fs::read_to_string(&answer).map_err(|e| e.to_string())?;
    let archive = catalog::archive_of(&text, project, ending)
        .ok_or("the latest release has nothing for this system")?;
    let file = room.join("packages.tar");
    fetch(&archive.url, &file, report)?;
    if sha256_of(&file).map_err(|e| e.to_string())? != archive.sha256 {
        return Err("the download is damaged".into());
    }
    open_archive(package, room)
}

/// Unpacks `packages.tar` in this directory.
fn open_archive(package: &str, room: &Path) -> Outcome<Vec<PathBuf>> {
    let tar = |arguments: &[&str]| {
        let output = Command::new("tar")
            .env("LC_ALL", "C")
            .current_dir(room)
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("tar: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err("the download cannot be unpacked".to_owned())
        }
    };
    let family = family_of(package);
    let names = catalog::packages_in(&tar(&["-tf", "packages.tar"])?, family)
        .ok_or("the download has no packages")?;
    let mut arguments = vec!["--no-same-owner", "-xf", "packages.tar", "--"];
    arguments.extend(names.iter().map(String::as_str));
    tar(&arguments)?;
    let _ = std::fs::remove_file(room.join("packages.tar"));
    let mut found = false;
    let files: Vec<PathBuf> = names.iter().map(|name| room.join(name)).collect();
    for file in &files {
        let name = package_name_of(file)?;
        if !name.starts_with(family) {
            return Err(format!("{name} does not belong there"));
        }
        found |= name == package;
    }
    if found {
        Ok(files)
    } else {
        Err(format!("{package} is missing in the download"))
    }
}

fn remove(app: &App, packages: &[String], report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    if let Origin::Flatpak(id) = app.origin {
        return removal::uninstall_flatpaks(&[id], report);
    }
    if let Origin::Entry { file, .. } = app.origin {
        run(
            &["rm", "-f", "--", &entry_file(file).to_string_lossy()],
            report,
        )?;
        if packages.is_empty() {
            return Ok(());
        }
    }
    let names: Vec<&str> = packages.iter().map(String::as_str).collect();
    apt("remove", &names, report)?;
    if let Origin::Repository { package, .. } = app.origin {
        let (list, key) = (source_list(package), catalog::keyring(package));
        run(&["rm", "-f", "--", &list, &key], report)?;
    }
    Ok(())
}

fn source_list(package: &str) -> String {
    format!("/etc/apt/sources.list.d/{package}.list")
}

fn copy_to_system(from: &Path, to: &str, report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    let from = from.to_string_lossy();
    run(&["install", "-D", "-m", "0644", "--", &from, to], report)
}

/// The key has to be the one the catalogue knows, and the only one.
fn check_key(key: &Path, fingerprint: &str, report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    if !Path::new("/usr/bin/gpg").exists() {
        refresh_lists(report);
        apt("install", &["gpg"], report)?;
    }
    match key_fingerprint(key)?.as_deref() {
        Some(found) if found == fingerprint => Ok(()),
        Some(found) => Err(format!("the signing key is not the expected one: {found}")),
        None => Err("the download is not a single signing key".into()),
    }
}

/// Lets gpg read a key without touching anybody's keyring.
fn key_fingerprint(key: &Path) -> Outcome<Option<String>> {
    // gpg refuses to work without this directory, although it stays empty.
    let home = key.with_extension("gnupg");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&home)
        .map_err(|e| format!("{}: {e}", home.display()))?;
    let output = Command::new("gpg")
        .args(["--batch", "--no-autostart", "--with-colons", "--show-keys"])
        .arg(key)
        .env("GNUPGHOME", &home)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output();
    let _ = std::fs::remove_dir_all(&home);
    let output = output.map_err(|e| format!("gpg: {e}"))?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr);
        return Err(text.lines().last().unwrap_or("gpg failed").to_owned());
    }
    Ok(only_fingerprint(&String::from_utf8_lossy(&output.stdout)).map(str::to_owned))
}

/// The fingerprint of the main key, if there is exactly one.
fn only_fingerprint(listing: &str) -> Option<&str> {
    let mut main = false;
    let mut found = None;
    for line in listing.lines() {
        let mut fields = line.split(':');
        match fields.next()? {
            "pub" => {
                if found.is_some() {
                    return None;
                }
                main = true;
            }
            "sub" => main = false,
            "fpr" if main && found.is_none() => found = fields.nth(8),
            _ => {}
        }
    }
    found
}

fn fetch(url: &str, file: &Path, report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    const LIMIT: u64 = 1024 * 1024 * 1024;
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build();
    let response = agent.get(url).call().map_err(|e| e.to_string())?;
    let size = response
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let mut from = std::io::Read::take(response.into_reader(), LIMIT);
    let mut to = std::fs::File::create(file).map_err(|e| e.to_string())?;
    let mut block = vec![0; 128 * 1024];
    let mut done = 0u64;
    loop {
        let read = std::io::Read::read(&mut from, &mut block).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        std::io::Write::write_all(&mut to, &block[..read]).map_err(|e| e.to_string())?;
        done += read as u64;
        if size > 0 {
            report(Some((done * 50 / size).min(50) as u8));
        }
    }
    if size > 0 && done != size {
        return Err("the download broke off".into());
    }
    to.sync_all().map_err(|e| e.to_string())
}

/// The file has to be the package it claims to be.
fn check_name(file: &Path, package: &str) -> Outcome<()> {
    match package_name_of(file) {
        Ok(name) if name == package => Ok(()),
        _ => Err(format!("the download is not {package}")),
    }
}

fn package_name_of(file: &Path) -> Outcome<String> {
    let output = Command::new("dpkg-deb")
        .arg("--field")
        .arg(file)
        .arg("Package")
        .output()
        .map_err(|e| format!("dpkg-deb: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(format!("{} is no package", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::{APT, Command, family_of, key_fingerprint, only_fingerprint, open_archive};

    /// Made for this test.
    const KEY: &str = "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\
        \n\
        mQENBGsr3MQBCADnbBtpIWvzdDW7wxziqHxVvrY4XDZ4tPtji1QACqu3E8JatpZo\n\
        7h7lEKLhtnjvIRxEWA5iINSw6gKRot8iZyRzM5n7wgJDSla7AbJrepCuQWYSqiSU\n\
        P0na6hJtl7FOADGU+c/ek7M5ndT4KTgcOFFc8Gvf5irxKCa+TSdvIH4qWb6w83ua\n\
        gjoFk243EWDbRIsznLcr2oitxyD9Ei3WNbU3gbntap23RGOwsgrz3Sa1+/jHtKm1\n\
        SGYtyC+C1PxWGgPE0BiD3ZKVP0OhPIBu927mNYPOWWVrKYuxVXKI8n2Jl6s0xYyL\n\
        reKK12amwO8VN4lpnuRbhR8CT7qlIW1ux4uBABEBAAG0FFRlc3QgPHRAZXhhbXBs\n\
        ZS5vcmc+iQFRBBMBCgA7FiEEhFe2fC9iBMF5lWuO3C6MJs2wmLkFAmsr3MQCGwMF\n\
        CwkIBwICIgIGFQoJCAsCBBYCAwECHgcCF4AACgkQ3C6MJs2wmLl+9Af/fdIJ1AWn\n\
        Wk77zEsn4N1DgrriqHeeY/UkMt5YMiOX014GZ4kWHfk8EfBhBfS1kskHO0t4sTpE\n\
        C9LankGMt1RtGnj2Ofp8B9CNOTBYnV1cHPK17EehHeGpsg1FwsbtZfB8lh1almjR\n\
        at61EhSwDf80QJE9Ze02hLC9lCR9VNL2eE7Km4yUhQDXSR9sm0QLAbQ2zxx/sToN\n\
        X+M9QztDangNt/+jKPKgV/ZfdC05mFPA77s15lFUFiCh12Zc+FnpSFloOJBD1V+p\n\
        cXhwsLlCsl/VazEMWO8PUBya6kBgUCHPX9VsgeEVxphj96q4+H9YKTh7GzM67SNl\n\
        VBkHezsMu+CxaA==\n\
        =gmi1\n\
        -----END PGP PUBLIC KEY BLOCK-----\n";

    #[test]
    fn reports_and_words_do_not_share_a_channel() {
        assert!(APT.contains(&"APT::Status-Fd=3"));
        // Closes the channel of the reports the way apt does, then a script of
        // a package says something.
        let apt = "echo pmstatus:x:50.0:y >&3; exec 3>&-; sh -ec 'echo Building the index; exit 0'";
        let output = Command::new(APT[0])
            .args(&APT[1..4])
            .args(["sh", "-c", apt])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "pmstatus:x:50.0:y\nBuilding the index\n"
        );
    }

    #[test]
    fn asks_gpg_for_the_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.asc");
        std::fs::write(&file, KEY).unwrap();
        assert_eq!(
            key_fingerprint(&file).unwrap().as_deref(),
            Some("8457B67C2F6204C179956B8EDC2E8C26CDB098B9")
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        std::fs::write(&file, "<html>not found</html>").unwrap();
        assert!(!matches!(key_fingerprint(&file), Ok(Some(_))));
    }

    #[test]
    fn opens_an_archive_with_packages() {
        let build = |names: &[(&str, &str)]| {
            let dir = tempfile::tempdir().unwrap();
            for (file, name) in names {
                let root = dir.path().join("root");
                std::fs::create_dir_all(root.join("DEBIAN")).unwrap();
                let control = format!(
                    "Package: {name}\nVersion: 1\nArchitecture: all\nMaintainer: a <a@example.org>\nDescription: a\n"
                );
                std::fs::write(root.join("DEBIAN/control"), control).unwrap();
                let done = Command::new("dpkg-deb")
                    .args(["--build", "--root-owner-group", "root", file])
                    .current_dir(dir.path())
                    .output()
                    .unwrap();
                assert!(done.status.success());
            }
            std::fs::write(dir.path().join("README"), "hello").unwrap();
            let packed = Command::new("sh")
                .args(["-c", "tar -cf packages.tar README *.deb && rm *.deb"])
                .current_dir(dir.path())
                .status()
                .unwrap();
            assert!(packed.success());
            dir
        };
        let good = build(&[
            ("hangover-wine_1_all.deb", "hangover-wine"),
            ("hangover-box_1_all.deb", "hangover-box"),
        ]);
        let files = open_archive("hangover-wine", good.path()).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.iter().all(|f| f.exists()));
        assert!(!good.path().join("packages.tar").exists());
        // Something else under a name that sounds right.
        let bad = build(&[("hangover-wine_1_all.deb", "bash")]);
        assert!(open_archive("hangover-wine", bad.path()).is_err());
        let half = build(&[("hangover-box_1_all.deb", "hangover-box")]);
        assert!(open_archive("hangover-wine", half.path()).is_err());
    }

    #[test]
    fn a_family_begins_alike() {
        assert_eq!(family_of("hangover-wine"), "hangover-");
        assert_eq!(family_of("code"), "code");
    }

    #[test]
    fn knows_the_main_key() {
        let one = "pub:-:4096:1:AA:1:::-:::scESC::::::23::0:\nfpr:::::::::ABCD:\nuid:-::::1::X::Me::::::::::0:\nsub:-:4096:1:BB:1::::::e::::::23:\nfpr:::::::::EF01:\n";
        assert_eq!(only_fingerprint(one), Some("ABCD"));
        assert_eq!(only_fingerprint(&format!("{one}{one}")), None);
        assert_eq!(only_fingerprint(""), None);
    }
}
