//! Carries out the self test, one check at a time. Each of them leaves the
//! deck the way it was.

use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pideck_core::catalog;
use pideck_core::journal::Status;
use pideck_core::programs;
use pideck_core::selftest::{self as rules, Answer, Check, Outcome, Verdict};
use pideck_core::setting::Source;
use pideck_core::{Profile, Setting, VERSION};
use zbus::Connection;

use crate::Shared;
use crate::hands::{Hands, settings_changed};
use crate::service::ApiError;
use crate::shares::Shares;
use crate::updater::Updater;

use Outcome::{Doubt, Failed, Passed, Skipped};

const DPKG_STATUS: &str = "/var/lib/dpkg/status";
const SECRETS: &str = "/etc/pideck";
/// Large enough to tell a slow card from a good one.
const SAMPLE_MB: usize = 64;

struct Inner {
    engine: Shared,
    hands: Hands,
    shares: Shares,
    updater: Updater,
    cache: PathBuf,
    simulated: bool,
    running: Mutex<bool>,
}

#[derive(Clone)]
pub struct SelfTest(Arc<Inner>);

/// Gives the place back, also if the caller goes away.
struct Turn<'a>(&'a Mutex<bool>);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = false;
    }
}

impl SelfTest {
    pub fn new(
        engine: Shared,
        hands: Hands,
        shares: Shares,
        updater: Updater,
        cache: PathBuf,
        simulated: bool,
    ) -> Self {
        Self(Arc::new(Inner {
            engine,
            hands,
            shares,
            updater,
            cache,
            simulated,
            running: Mutex::new(false),
        }))
    }

    pub async fn run(&self, connection: &Connection, check: Check) -> Result<Answer, ApiError> {
        let _turn = {
            let mut running = self
                .0
                .running
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if std::mem::replace(&mut *running, true) {
                return Err(ApiError::Busy("another check is running".into()));
            }
            Turn(&self.0.running)
        };
        let verdict = match check {
            Check::Sensors => self.sensors().await,
            Check::Power => {
                let snapshot = self.0.engine.with(|e| e.snapshot().clone()).await;
                rules::power(&snapshot)
            }
            Check::Fan => self.fan().await,
            Check::Undo => self.undo(connection).await,
            Check::Trial => self.trial().await,
            Check::Ssd => {
                self.0
                    .engine
                    .with(|e| {
                        let machine = e.machine().clone();
                        rules::ssd(&machine, e.snapshot())
                    })
                    .await
            }
            Check::Disk => self.disk().await,
            Check::Switches => self.switches().await,
            Check::Services => self.services().await,
            Check::Online => self.online().await,
            Check::Shares => self.shares().await,
            Check::Health => self.health(connection).await,
            other if self.0.simulated => pretend(other),
            Check::Software => blocking(software).await,
            Check::Parts => blocking(parts).await,
            Check::Watchdog => blocking(watchdog).await,
            Check::Secrets => blocking(|| secrets(Path::new(SECRETS))).await,
            Check::Packages => blocking(packages).await,
            Check::Time => blocking(time).await,
        };
        tracing::info!(
            "self test, {}: {:?} {} {}",
            check.name(),
            verdict.0,
            verdict.1,
            verdict.2
        );
        Ok(Answer::new(check, verdict))
    }

    async fn sensors(&self) -> Verdict {
        let first = self.0.engine.with(|e| e.snapshot().clone()).await;
        // Whoever watches gets a new one every second.
        tokio::time::sleep(Duration::from_millis(2300)).await;
        let second = self.0.engine.with(|e| e.snapshot().clone()).await;
        rules::sensors(&first, &second)
    }

    async fn fan(&self) -> Verdict {
        let engine = &self.0.engine;
        let step = async |percent: u8, seconds: u64| {
            engine.with(move |e| e.hold_fan(Some(percent))).await;
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            engine.with(|e| e.fan_now()).await
        };
        let present = engine.with(|e| e.machine().has_fan).await;
        if !present {
            return rules::fan(false, Default::default(), Default::default());
        }
        let fast = step(rules::FAN_FAST, 4).await;
        let slow = step(rules::FAN_SLOW, 4).await;
        engine.with(|e| e.hold_fan(None)).await;
        rules::fan(true, fast, slow)
    }

    /// The whole way of a change: journal, hardware, and back again.
    async fn undo(&self, connection: &Connection) -> Verdict {
        let verdict = self
            .0
            .engine
            .with(|e| {
                let before = e.config().profile;
                if e.follows(before).is_none() {
                    return (Skipped, "no-clock", String::new());
                }
                let other = match before {
                    Profile::Quiet => Profile::Balanced,
                    _ => Profile::Quiet,
                };
                let facts = format!("{} → {} → {}", before.name(), other.name(), before.name());
                let id = match e.change(Setting::Profile(other), Source::System, None) {
                    Ok(Some(id)) => id,
                    Ok(None) => return (Failed, "not-followed", facts),
                    Err(error) => return (Failed, "not-followed", error.to_string()),
                };
                let followed = e.follows(other) == Some(true);
                if let Err(error) = e.undo(id, Source::System, None) {
                    return (Failed, "not-undone", error.to_string());
                }
                let back = e.follows(before) == Some(true) && e.config().profile == before;
                let noted = e
                    .entries(1)
                    .is_ok_and(|all| all.iter().all(|entry| entry.status == Status::Applied));
                match (followed, back && noted, e.journal_is_sound()) {
                    (false, _, _) => (Failed, "not-followed", facts),
                    (_, false, _) => (Failed, "not-undone", facts),
                    (_, _, false) => (Failed, "damaged", facts),
                    _ => (Passed, "", facts),
                }
            })
            .await;
        settings_changed(connection, "profile").await;
        verdict
    }

    async fn trial(&self) -> Verdict {
        self.0
            .engine
            .with(|e| {
                let status = e.boot_status();
                if !status.available {
                    return (Failed, "no-config", String::new());
                }
                if status.trial.as_ref().is_some_and(|t| t.running) {
                    return (Passed, "", shown(&status.running));
                }
                // Anything but the regular values is only kept out of a trial.
                let kept = e
                    .entries(500)
                    .unwrap_or_default()
                    .into_iter()
                    .find_map(|entry| match entry.after {
                        Setting::Boot(config)
                            if entry.status == Status::Applied && !config.is_stock() =>
                        {
                            Some(shown(&config))
                        }
                        _ => None,
                    });
                match kept {
                    Some(facts) => (Passed, "", facts),
                    None => (Skipped, "never", String::new()),
                }
            })
            .await
    }

    async fn disk(&self) -> Verdict {
        let free = self
            .0
            .engine
            .with(|e| e.snapshot().disk.map_or(0.0, |d| d.free_gb))
            .await;
        let file = self.0.cache.join("selftest");
        blocking(move || {
            let measured = measure(&file);
            let _ = std::fs::remove_file(&file);
            match measured {
                Ok((write, read)) => rules::disk(free, write, read),
                Err(e) => (Failed, "read-only", e.to_string()),
            }
        })
        .await
    }

    async fn switches(&self) -> Verdict {
        let tweaks = self.0.engine.with(|e| e.tweaks()).await;
        blocking(move || {
            let closed = tweaks.closed();
            let offers = tweaks.overview().tweaks;
            let count = |wanted: fn(&pideck_core::tweak::Offer) -> bool| {
                offers.iter().filter(|o| wanted(o)).count()
            };
            if !closed.is_empty() {
                return (Failed, "closed", closed.join(", "));
            }
            let facts = format!("{} / {}", count(|o| o.on), count(|o| o.possible));
            (Passed, "", facts)
        })
        .await
    }

    async fn services(&self) -> Verdict {
        let services = self.0.engine.with(|e| e.services()).await;
        blocking(move || {
            let failed: Vec<String> = services.failed().into_iter().map(|u| u.name).collect();
            if failed.is_empty() {
                (Passed, "", String::new())
            } else {
                (Doubt, "failed", failed.join(", "))
            }
        })
        .await
    }

    async fn online(&self) -> Verdict {
        let begun = Instant::now();
        let asked = self.0.updater.check().await;
        let status = self.0.updater.status().await;
        match (asked, status.offered) {
            (Err(ApiError::Busy(_)), _) => (Skipped, "busy", String::new()),
            (Err(e), _) => {
                let message = e.message();
                let last = message.rsplit(": ").next().unwrap_or_default();
                (Failed, "offline", last.to_owned())
            }
            (Ok(()), Some(newer)) => (Doubt, "update", format!("{VERSION} → {}", newer.version)),
            (Ok(()), None) => (
                Passed,
                "",
                format!("GitHub {} ms, {VERSION}", begun.elapsed().as_millis()),
            ),
        }
    }

    async fn shares(&self) -> Verdict {
        let paths: Vec<PathBuf> = self.0.shares.paths().await;
        blocking(move || {
            if paths.is_empty() {
                return (Skipped, "none", String::new());
            }
            let reached = paths.iter().filter(|path| can_list(path)).count();
            let facts = format!("{reached} / {}", paths.len());
            if reached == paths.len() {
                (Passed, "", facts)
            } else {
                (Doubt, "away", facts)
            }
        })
        .await
    }

    async fn health(&self, connection: &Connection) -> Verdict {
        match self.0.hands.check(connection).await {
            Ok(report) => {
                let kinds: Vec<&str> = report
                    .findings
                    .iter()
                    .filter(|f| !f.hidden)
                    .map(|f| f.kind)
                    .collect();
                if kinds.is_empty() {
                    (Passed, "", String::new())
                } else {
                    (Doubt, "findings", kinds.join(", "))
                }
            }
            Err(e) => (Failed, "damaged", e.message()),
        }
    }
}

fn shown(config: &pideck_core::boot::BootConfig) -> String {
    let mut parts = Vec::new();
    if let Some(mhz) = config.arm_mhz {
        parts.push(format!("{mhz} MHz"));
    }
    if config.voltage_mv > 0 {
        parts.push(format!("+{} mV", config.voltage_mv));
    }
    if let Some(mhz) = config.gpu_mhz {
        parts.push(format!("GPU {mhz} MHz"));
    }
    if config.pcie_gen3 {
        parts.push("PCIe Gen 3".into());
    }
    if parts.is_empty() {
        parts.push("config.txt".into());
    }
    parts.join(", ")
}

async fn blocking(work: impl FnOnce() -> Verdict + Send + 'static) -> Verdict {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|e| (Failed, "damaged", e.to_string()))
}

/// Writes and reads megabytes per second, `None` if something else came back.
fn measure(path: &Path) -> std::io::Result<(f32, Option<f32>)> {
    // Different in every block, so that nothing can take a short cut.
    let block = |n: usize| -> Vec<u8> {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64 ^ (n as u64 + 1);
        let mut bytes = Vec::with_capacity(1 << 20);
        while bytes.len() < 1 << 20 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            bytes.extend_from_slice(&state.to_le_bytes());
        }
        bytes
    };
    let speed = |begun: Instant| SAMPLE_MB as f32 / begun.elapsed().as_secs_f32().max(0.001);
    let blocks: Vec<Vec<u8>> = (0..4).map(block).collect();
    let mut file = std::fs::File::options()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(path)?;
    let begun = Instant::now();
    for n in 0..SAMPLE_MB {
        file.write_all(&blocks[n % blocks.len()])?;
    }
    file.sync_all()?;
    let write = speed(begun);
    // Otherwise it would come out of the memory.
    let _ = rustix::fs::fadvise(&file, 0, None, rustix::fs::Advice::DontNeed);
    file.seek(SeekFrom::Start(0))?;
    let begun = Instant::now();
    let mut same = true;
    let mut found = vec![0; 1 << 20];
    for n in 0..SAMPLE_MB {
        file.read_exact(&mut found)?;
        same &= found == blocks[n % blocks.len()];
    }
    Ok((write, same.then(|| speed(begun))))
}

/// In a process of its own, because a folder on a NAS that has gone would hold
/// up whoever looks at it.
fn can_list(path: &Path) -> bool {
    Command::new("timeout")
        .args(["-k", "1", "10", "ls", "--"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn output(program: &str, args: &[&str]) -> Option<(bool, String)> {
    let output = Command::new(program)
        .env("LC_ALL", "C")
        .env_remove("NOTIFY_SOCKET")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        text += &String::from_utf8_lossy(&output.stderr);
    }
    Some((output.status.success(), text.trim().to_owned()))
}

fn software() -> Verdict {
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    let installed = catalog::versions(&read(DPKG_STATUS), &["pideck".into()])
        .remove("pideck")
        .map(|v| v.replace('~', "-"));
    let release = read("/etc/os-release");
    let field = |key: &str| {
        release
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim_matches('"').to_owned())
            .unwrap_or_default()
    };
    let facts = format!(
        "Pi-Deck {VERSION}, {}, {}, {}K",
        field("PRETTY_NAME"),
        read("/proc/sys/kernel/osrelease").trim(),
        rustix::param::page_size() / 1024
    );
    if installed.is_some_and(|v| v != VERSION) {
        return (Failed, "old-service", facts);
    }
    if field("VERSION_CODENAME") != "trixie" {
        return (Doubt, "other-system", facts);
    }
    (Passed, "", facts)
}

fn parts() -> Verdict {
    let status = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
    let missing = programs::missing_parts(&status);
    if missing.is_empty() {
        (Passed, "", String::new())
    } else {
        (Doubt, "missing", missing.join(", "))
    }
}

fn watchdog() -> Verdict {
    if !Path::new("/dev/watchdog0").exists() {
        return (Failed, "none", String::new());
    }
    let setting = output(
        "systemctl",
        &["show", "--property=RuntimeWatchdogUSec", "--value"],
    )
    .map(|(_, text)| text)
    .unwrap_or_default();
    if ["", "0", "infinity"].contains(&setting.as_str()) {
        return (Doubt, "off", String::new());
    }
    (Passed, "", setting)
}

fn secrets(directory: &Path) -> Verdict {
    let mode = |path: &Path| {
        std::fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o777)
            .ok()
    };
    let Some(outer) = mode(directory) else {
        return (Failed, "missing", directory.display().to_string());
    };
    let files: Vec<PathBuf> = std::fs::read_dir(directory.join("credentials"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    let open = files
        .iter()
        .filter(|file| mode(file).is_none_or(|m| m & 0o077 != 0))
        .count();
    let facts = format!("{outer:o}, {} × 600", files.len());
    if outer & 0o077 != 0 || open > 0 {
        return (Failed, "open", facts);
    }
    (Passed, "", facts)
}

fn packages() -> Verdict {
    let status = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
    let count = catalog::installed_packages(&status).len();
    let broken = |(_, text): (bool, String)| (Failed, "broken", last_line(&text));
    match output("dpkg", &["--audit"]) {
        Some((true, text)) if text.is_empty() => {}
        Some(answer) => return broken(answer),
        None => return (Failed, "broken", "dpkg".into()),
    }
    // Does nothing, but complains if something does not fit together.
    match output("apt-get", &["--simulate", "install"]) {
        Some((true, _)) => (Passed, "", count.to_string()),
        Some(answer) => broken(answer),
        None => (Failed, "broken", "apt-get".into()),
    }
}

fn last_line(text: &str) -> String {
    text.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .chars()
        .take(160)
        .collect()
}

fn time() -> Verdict {
    let (_, text) = output(
        "timedatectl",
        &["show", "--property=NTPSynchronized,Timezone"],
    )
    .unwrap_or_default();
    let field = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .unwrap_or_default()
            .to_owned()
    };
    if field("NTPSynchronized") == "yes" {
        (Passed, "", field("Timezone"))
    } else {
        (Doubt, "not-set", field("Timezone"))
    }
}

/// Nothing of this exists in the simulation.
fn pretend(check: Check) -> Verdict {
    match check {
        Check::Software => (
            Passed,
            "",
            format!("Pi-Deck {VERSION}, Debian 13, 6.18.0, 16K"),
        ),
        Check::Parts => (Doubt, "missing", "ffmpeg".into()),
        Check::Watchdog => (Passed, "", "15s".into()),
        Check::Secrets => (Passed, "", "700, 2 × 600".into()),
        Check::Packages => (Passed, "", "2143".into()),
        _ => (Passed, "", "Europe/Berlin".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_a_disk_and_leaves_nothing_wrong() {
        let dir = tempfile::tempdir().unwrap();
        let (write, read) = measure(&dir.path().join("file")).unwrap();
        assert!(write > 0.0 && read.is_some_and(|r| r > 0.0));
        assert!(measure(&dir.path().join("none/file")).is_err());
    }

    #[test]
    fn passwords_are_for_nobody_else() {
        let dir = tempfile::tempdir().unwrap();
        let place = dir.path().join("pideck");
        assert_eq!(secrets(&place).1, "missing");
        let set = |path: &Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        std::fs::create_dir_all(place.join("credentials")).unwrap();
        let file = place.join("credentials/nas");
        std::fs::write(&file, "x").unwrap();
        set(&place, 0o700);
        set(&file, 0o600);
        assert_eq!(secrets(&place), (Passed, "", "700, 1 × 600".into()));
        set(&file, 0o640);
        assert_eq!(secrets(&place).0, Failed);
        set(&file, 0o600);
        set(&place, 0o755);
        assert_eq!(secrets(&place).1, "open");
    }
}
