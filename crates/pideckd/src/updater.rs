//! Loads updates from GitHub releases and installs them with apt.
//!
//! The installation runs in its own systemd unit, because the package replaces
//! and restarts this daemon. Whether it worked is decided by the next start,
//! see `Engine::recover`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use pideck_core::setting::Source;
use pideck_core::update::{
    self, Candidate, Channel, MAX_PACKAGE_BYTES, REPOSITORIES, Release, find_checksum, is_newer,
    sha256_of,
};
use pideck_core::{OBJECT_PATH, VERSION, now_ms};
use serde::Serialize;
use zbus::Connection;
use zbus::object_server::SignalEmitter;

use crate::Shared;
use crate::service::{ApiError, UpdatesApi};

const TOKEN_FILE: &str = "/etc/pideck/credentials/github-token";
const FIRST_CHECK: Duration = Duration::from_secs(120);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);
/// Answers of the GitHub API are far smaller.
const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Idle,
    Checking,
    Downloading,
    Installing,
}

/// Clients translate the kind, the message is for the log and for experts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FaultKind {
    Offline,
    /// The repository is private and no valid token is stored.
    NoAccess,
    BadPackage,
    NotAvailable,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Fault {
    pub kind: FaultKind,
    pub message: String,
}

impl Fault {
    fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl From<Fault> for ApiError {
    fn from(fault: Fault) -> Self {
        Self::Failed(fault.message)
    }
}

impl From<pideck_core::Error> for Fault {
    fn from(error: pideck_core::Error) -> Self {
        Self::new(FaultKind::Failed, error.to_string())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub installed: &'static str,
    pub channel: &'static str,
    pub phase: Phase,
    /// Percent of the download.
    pub progress: u8,
    /// Newer release that can be installed.
    pub offered: Option<Candidate>,
    /// Milliseconds since the Unix epoch.
    pub checked: Option<u64>,
    pub fault: Option<Fault>,
}

struct Inner {
    engine: Shared,
    cache: PathBuf,
    simulated: bool,
    status: Mutex<Status>,
    connection: OnceLock<Connection>,
}

#[derive(Clone)]
pub struct Updater(Arc<Inner>);

impl Updater {
    pub fn new(engine: Shared, cache: PathBuf, simulated: bool) -> Self {
        if !simulated {
            tidy(&cache);
        }
        Self(Arc::new(Inner {
            engine,
            cache,
            simulated,
            status: Mutex::new(Status {
                installed: VERSION,
                channel: Channel::default().name(),
                phase: Phase::Idle,
                progress: 0,
                offered: None,
                checked: None,
                fault: None,
            }),
            connection: OnceLock::new(),
        }))
    }

    /// From now on status changes are announced as a signal.
    pub fn announce_on(&self, connection: Connection) {
        let _ = self.0.connection.set(connection);
    }

    fn lock(&self) -> MutexGuard<'_, Status> {
        self.0.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn channel(&self) -> Channel {
        self.0.engine.with(|e| e.config().update_channel).await
    }

    pub async fn status(&self) -> Status {
        let channel = self.channel().await.name();
        let mut status = self.lock();
        status.channel = channel;
        status.clone()
    }

    async fn set(&self, change: impl FnOnce(&mut Status)) {
        change(&mut self.lock());
        let status = self.status().await;
        let Some(connection) = self.0.connection.get() else {
            return;
        };
        let announce = async {
            let emitter = SignalEmitter::new(connection, OBJECT_PATH)?;
            let text = serde_json::to_string(&status).unwrap_or_default();
            UpdatesApi::status_changed(&emitter, &text).await
        };
        if let Err(e) = announce.await {
            tracing::warn!("cannot announce the update status: {e}");
        }
    }

    /// Claims the updater for one job at a time.
    fn claim(&self, phase: Phase) -> Result<(), ApiError> {
        let mut status = self.lock();
        if status.phase != Phase::Idle {
            return Err(ApiError::Busy("an update job is already running".into()));
        }
        status.phase = phase;
        status.progress = 0;
        status.fault = None;
        Ok(())
    }

    pub async fn check_daily(self) {
        if self.0.simulated {
            return;
        }
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            let wanted = self.0.engine.with(|e| e.config().update_check).await;
            if wanted {
                if let Err(e) = self.check().await {
                    tracing::info!("no update check: {e}");
                }
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    }

    pub async fn check(&self) -> Result<(), ApiError> {
        self.claim(Phase::Checking)?;
        self.set(|_| {}).await;
        let channel = self.channel().await;
        let releases = self.releases().await;
        let fault = releases.as_ref().err().cloned();
        self.set(|s| {
            s.phase = Phase::Idle;
            match releases {
                Ok(list) => {
                    s.checked = Some(now_ms());
                    s.offered = update::newest(&list, channel, architecture())
                        .filter(|c| is_newer(&c.version, VERSION));
                }
                Err(fault) => s.fault = Some(fault),
            }
        })
        .await;
        fault.map_or(Ok(()), |f| Err(f.into()))
    }

    async fn releases(&self) -> Result<Vec<Release>, Fault> {
        if self.0.simulated {
            tokio::time::sleep(Duration::from_millis(800)).await;
            return Ok(simulated_releases());
        }
        blocking(|| {
            let remote = Remote::new();
            let ask = |name: &str| {
                let url = format!("https://api.github.com/repos/{name}/releases?per_page=30");
                remote.text(&url, "application/vnd.github+json")
            };
            let [name, before] = REPOSITORIES;
            let text = match ask(name) {
                Err(fault) if fault.kind == FaultKind::NoAccess => ask(before)?,
                other => other?,
            };
            serde_json::from_str(&text)
                .map_err(|e| Fault::new(FaultKind::Failed, format!("unexpected answer: {e}")))
        })
        .await
    }

    pub async fn install_offered(&self, source: Source, uid: Option<u32>) -> Result<i64, ApiError> {
        let offered = self
            .lock()
            .offered
            .clone()
            .ok_or_else(|| ApiError::NotFound("no update is offered".into()))?;
        self.claim(Phase::Downloading)?;
        self.install(offered, source, uid, None).await
    }

    /// Goes to a particular version, used for taking an update back.
    pub async fn install_version(
        &self,
        version: String,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        self.claim(Phase::Downloading)?;
        let found = self.releases().await.and_then(|list| {
            update::exact(&list, &version, architecture()).ok_or_else(|| {
                Fault::new(
                    FaultKind::NotAvailable,
                    format!("version {version} is no longer available"),
                )
            })
        });
        match found {
            Ok(candidate) => self.install(candidate, source, uid, undo_of).await,
            Err(fault) => {
                self.give_up(fault.clone()).await;
                Err(fault.into())
            }
        }
    }

    async fn give_up(&self, fault: Fault) {
        tracing::warn!("update failed: {}", fault.message);
        self.set(|s| {
            s.phase = Phase::Idle;
            s.progress = 0;
            s.fault = Some(fault);
        })
        .await;
    }

    async fn install(
        &self,
        candidate: Candidate,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        self.set(|_| {}).await;
        let package = match self.fetch(&candidate).await {
            Ok(package) => package,
            Err(fault) => {
                self.give_up(fault.clone()).await;
                return Err(fault.into());
            }
        };
        let version = candidate.version.clone();
        let entry = self
            .0
            .engine
            .with(move |e| e.begin_update(&version, source, uid, undo_of))
            .await;
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                self.give_up(e.into()).await;
                return Err(ApiError::Failed("cannot write the journal".into()));
            }
        };
        self.set(|s| s.phase = Phase::Installing).await;
        tracing::info!("installing version {}", candidate.version);

        // Usually the package restarts this daemon before the job is done, so
        // only a failure is ever seen here.
        let updater = self.clone();
        tokio::spawn(async move {
            let simulated = updater.0.simulated;
            let result = blocking(move || run_apt(&package, simulated)).await;
            let fault = result.err().unwrap_or_else(|| {
                Fault::new(
                    FaultKind::Failed,
                    "the package was installed, but the daemon was not restarted",
                )
            });
            let message = fault.message.clone();
            if let Err(e) = updater
                .0
                .engine
                .with(move |e| e.fail_update(entry, &message))
                .await
            {
                tracing::error!("cannot write the journal: {e}");
            }
            updater.give_up(fault).await;
        });
        Ok(entry)
    }

    /// Returns a verified package, from the cache if it is already there.
    async fn fetch(&self, candidate: &Candidate) -> Result<PathBuf, Fault> {
        if self.0.simulated {
            for progress in (0..=100).step_by(5) {
                self.set(|s| s.progress = progress).await;
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
            return Ok(self.0.cache.join(&candidate.file));
        }
        let (progress, mut steps) = tokio::sync::watch::channel(0u8);
        let watcher = self.clone();
        let reporter = tokio::spawn(async move {
            while steps.changed().await.is_ok() {
                let percent = *steps.borrow_and_update();
                watcher.set(|s| s.progress = percent).await;
            }
        });
        let cache = self.0.cache.clone();
        let candidate = candidate.clone();
        let result =
            blocking(move || download(&Remote::new(), &candidate, &cache, &progress)).await;
        let _ = reporter.await;
        result
    }
}

async fn blocking<T, F>(work: F) -> Result<T, Fault>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, Fault> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|e| Err(Fault::new(FaultKind::Failed, e.to_string())))
}

/// Every update leaves its package behind. The one before this version stays,
/// for the way back by hand, older ones and broken downloads go.
fn tidy(cache: &Path) {
    let Ok(current) = semver::Version::parse(VERSION) else {
        return;
    };
    let mut older = Vec::new();
    for entry in fs::read_dir(cache).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix("pideck_")) else {
            continue;
        };
        if rest.ends_with(".part") {
            let _ = fs::remove_file(entry.path());
            continue;
        }
        let version = rest
            .strip_suffix(".deb")
            .and_then(|r| r.split_once('_'))
            .and_then(|(version, _)| semver::Version::parse(version).ok());
        if let Some(version) = version.filter(|v| *v < current) {
            older.push((version, entry.path()));
        }
    }
    older.sort();
    older.pop();
    for (_, path) in older {
        if let Err(e) = fs::remove_file(&path) {
            tracing::warn!("cannot remove {}: {e}", path.display());
        }
    }
}

/// Debian's name for the architecture of this build.
fn architecture() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        other => other,
    }
}

// ---------------------------------------------------------------- download

/// Nothing else is ever asked for, whatever an answer says.
fn is_ours(url: &str) -> bool {
    REPOSITORIES.iter().any(|name| {
        url.strip_prefix("https://api.github.com/repos/")
            .and_then(|rest| rest.strip_prefix(name))
            .and_then(|rest| rest.strip_prefix("/releases"))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?']))
    })
}

struct Remote {
    agent: ureq::Agent,
    token: Option<String>,
}

impl Remote {
    fn new() -> Self {
        // Redirects to the file server drop the token, that is ureq's default.
        let agent = ureq::AgentBuilder::new()
            .https_only(true)
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(30))
            .user_agent(concat!("pideck/", env!("CARGO_PKG_VERSION")))
            .build();
        let token = fs::read_to_string(TOKEN_FILE)
            .ok()
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty());
        Self { agent, token }
    }

    fn get(&self, url: &str, accept: &str) -> Result<ureq::Response, Fault> {
        if !is_ours(url) {
            return Err(Fault::new(
                FaultKind::BadPackage,
                format!("unexpected address: {url}"),
            ));
        }
        let mut request = self
            .agent
            .get(url)
            .set("Accept", accept)
            .set("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        request.call().map_err(|e| match e {
            ureq::Error::Status(401 | 403 | 404, _) => Fault::new(
                FaultKind::NoAccess,
                format!(
                    "GitHub refuses access to {}, see {TOKEN_FILE}",
                    REPOSITORIES[0]
                ),
            ),
            ureq::Error::Status(code, _) => {
                Fault::new(FaultKind::Failed, format!("GitHub answered with {code}"))
            }
            ureq::Error::Transport(t) => Fault::new(FaultKind::Offline, t.to_string()),
        })
    }

    fn text(&self, url: &str, accept: &str) -> Result<String, Fault> {
        let mut text = String::new();
        self.get(url, accept)?
            .into_reader()
            .take(MAX_TEXT_BYTES)
            .read_to_string(&mut text)
            .map_err(|e| Fault::new(FaultKind::Offline, e.to_string()))?;
        Ok(text)
    }
}

fn download(
    remote: &Remote,
    candidate: &Candidate,
    cache: &Path,
    progress: &tokio::sync::watch::Sender<u8>,
) -> Result<PathBuf, Fault> {
    const BINARY: &str = "application/octet-stream";
    let sums = remote.text(&candidate.checksums_url, BINARY)?;
    let expected = find_checksum(&sums, &candidate.file).ok_or_else(|| {
        Fault::new(
            FaultKind::BadPackage,
            format!("no checksum for {}", candidate.file),
        )
    })?;

    let target = cache.join(&candidate.file);
    if target.exists() && sha256_of(&target)? == expected {
        return check_package(target, candidate);
    }

    let partial = target.with_extension("part");
    let response = remote.get(&candidate.package_url, BINARY)?;
    let mut reader = response.into_reader().take(MAX_PACKAGE_BYTES + 1);
    let written = save(&mut reader, &partial, candidate.size, progress)?;
    if written > MAX_PACKAGE_BYTES {
        let _ = fs::remove_file(&partial);
        return Err(Fault::new(
            FaultKind::BadPackage,
            "the package is too large",
        ));
    }
    let found = sha256_of(&partial)?;
    if found != expected {
        let _ = fs::remove_file(&partial);
        return Err(Fault::new(
            FaultKind::BadPackage,
            format!("wrong checksum: {found} instead of {expected}"),
        ));
    }
    fs::rename(&partial, &target)
        .map_err(|e| Fault::new(FaultKind::Failed, format!("{}: {e}", target.display())))?;
    check_package(target, candidate)
}

fn save(
    reader: &mut impl Read,
    path: &Path,
    size: u64,
    progress: &tokio::sync::watch::Sender<u8>,
) -> Result<u64, Fault> {
    let failed =
        |e: std::io::Error| Fault::new(FaultKind::Failed, format!("{}: {e}", path.display()));
    let mut file = File::create(path).map_err(failed)?;
    let mut buffer = vec![0; 64 * 1024];
    let mut written = 0u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|e| Fault::new(FaultKind::Offline, e.to_string()))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(failed)?;
        written += read as u64;
        let percent = (written * 100 / size.max(1)).min(100) as u8;
        progress.send_if_modified(|p| std::mem::replace(p, percent) != percent);
    }
    file.sync_all().map_err(failed)?;
    Ok(written)
}

/// The checksum proves that the file arrived intact, this that it is the
/// right package.
fn check_package(package: PathBuf, candidate: &Candidate) -> Result<PathBuf, Fault> {
    let output = Command::new("dpkg-deb")
        .arg("--field")
        .arg(&package)
        .args(["Package", "Version", "Architecture"])
        .output()
        .map_err(|e| Fault::new(FaultKind::Failed, format!("dpkg-deb: {e}")))?;
    if !output.status.success() {
        return Err(Fault::new(FaultKind::BadPackage, "not a Debian package"));
    }
    let control = String::from_utf8_lossy(&output.stdout);
    update::check_control(&control, &candidate.version, architecture())
        .map_err(|e| Fault::new(FaultKind::BadPackage, e.to_string()))?;
    Ok(package)
}

/// Blocks until apt is done, or until this daemon is replaced by it.
fn run_apt(package: &Path, simulated: bool) -> Result<(), Fault> {
    if simulated {
        std::thread::sleep(Duration::from_secs(2));
        return Err(Fault::new(
            FaultKind::Failed,
            "the simulation does not install anything",
        ));
    }
    // apt refuses to work as long as something else is not finished.
    crate::packages::finish_begun(&|_| {});
    let output = Command::new("systemd-run")
        .env_remove("NOTIFY_SOCKET")
        .args([
            "--unit=pideck-update",
            "--description=Pi-Deck update",
            "--collect",
            "--quiet",
            "--wait",
            "--setenv=DEBIAN_FRONTEND=noninteractive",
            "--",
        ])
        .args(crate::packages::HELD)
        .args([
            "apt-get",
            "install",
            "--yes",
            "--allow-downgrades",
            "--no-install-recommends",
            "-o",
            "Dpkg::Options::=--force-confold",
        ])
        .arg(package)
        .output()
        .map_err(|e| Fault::new(FaultKind::Failed, format!("systemd-run: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    Err(Fault::new(
        FaultKind::Failed,
        "apt could not install the package, see journalctl -u pideck-update",
    ))
}

/// Always one step ahead of the running version.
fn simulated_releases() -> Vec<Release> {
    let version = semver::Version::parse(VERSION)
        .map(|v| semver::Version::new(v.major, v.minor + 1, 0).to_string())
        .unwrap_or_default();
    let file = format!("pideck_{version}_{}.deb", architecture());
    let text = serde_json::json!([{
        "tag_name": format!("v{version}"),
        "body": "Simulated release for trying out the interface.\n\n- Faster start\n- New fan preset",
        "published_at": "2026-12-23T08:00:00Z",
        "assets": [
            { "name": file, "url": "", "size": 6_400_000 },
            { "name": update::CHECKSUM_FILE, "url": "", "size": 100 },
        ],
    }]);
    serde_json::from_value(text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_release_is_offered() {
        let list = simulated_releases();
        let offered = update::newest(&list, Channel::Stable, architecture()).unwrap();
        assert!(is_newer(&offered.version, VERSION));
    }

    #[test]
    fn knows_both_names_of_the_repository() {
        for name in ["Pi-Deck", "Pi-Deck-Companion"] {
            let base = format!("https://api.github.com/repos/Screase3D/{name}/releases");
            assert!(is_ours(&format!("{base}?per_page=30")));
            assert!(is_ours(&format!("{base}/assets/1")));
            assert!(!is_ours(&format!("{base}x/assets/1")));
        }
        assert!(!is_ours(
            "https://api.github.com/repos/Screase3D/Pi-Deck-Other/releases"
        ));
    }

    #[test]
    fn only_talks_to_the_own_repository() {
        let remote = Remote::new();
        for url in [
            "https://example.com/pideck.deb",
            "http://api.github.com/repos/Screase3D/Pi-Deck/releases",
            "https://api.github.com/repos/someone/else/releases",
        ] {
            let fault = remote.get(url, "*/*").unwrap_err();
            assert_eq!(fault.kind, FaultKind::BadPackage);
        }
    }

    #[test]
    fn saves_and_reports_progress() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file.part");
        let (progress, steps) = tokio::sync::watch::channel(0);
        let data = vec![7u8; 200_000];
        let written = save(&mut data.as_slice(), &path, 200_000, &progress).unwrap();
        assert_eq!(written, 200_000);
        assert_eq!(*steps.borrow(), 100);
        assert_eq!(fs::read(&path).unwrap(), data);
    }

    #[test]
    fn keeps_one_package_from_before() {
        let dir = tempfile::tempdir().unwrap();
        let current = format!("pideck_{VERSION}_arm64.deb");
        for name in [
            "pideck_0.1.0_arm64.deb",
            "pideck_0.9.0_arm64.deb",
            "pideck_0.10.0_arm64.deb",
            "pideck_0.11.0_arm64.part",
            "pideck_99.0.0_arm64.deb",
            "other.deb",
            &current,
        ] {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        tidy(dir.path());
        let mut left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        let mut expected = vec![
            "other.deb",
            "pideck_0.10.0_arm64.deb",
            &current,
            "pideck_99.0.0_arm64.deb",
        ];
        expected.sort_unstable();
        assert_eq!(left, expected);
    }

    #[test]
    fn refuses_a_file_that_is_no_package() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("package.deb");
        fs::write(&path, "nonsense").unwrap();
        let candidate =
            update::newest(&simulated_releases(), Channel::Stable, architecture()).unwrap();
        let fault = check_package(path, &candidate).unwrap_err();
        assert_eq!(fault.kind, FaultKind::BadPackage);
    }
}
