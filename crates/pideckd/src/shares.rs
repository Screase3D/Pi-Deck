//! Connects shared folders of a NAS. systemd mounts them when somebody looks
//! and lets go when nobody does, so a missing network never blocks anything.

use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use pideck_core::setting::Source;
use pideck_core::share::{self, Share};
use pideck_core::store::write_atomically;
use serde::{Deserialize, Serialize};
use zbus::Connection;
use zbus::zvariant::Value;

use crate::Shared;
use crate::service::ApiError;

const CREDENTIALS: &str = "/etc/pideck/credentials";
const SMB: u16 = 445;
/// Microseconds until an unused folder is let go.
const IDLE: u64 = 15 * 60 * 1_000_000;
/// How long switching off may wait for shared folders.
const PATIENCE: Duration = Duration::from_secs(4);

/// What the user has typed in.
#[derive(Deserialize)]
pub struct Wish {
    host: String,
    name: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    password: String,
}

#[derive(Serialize)]
pub struct Listed {
    #[serde(flatten)]
    share: Share,
    path: PathBuf,
    /// `connected`, `waiting` for somebody to look, or `off`.
    state: &'static str,
}

struct Inner {
    engine: Shared,
    /// Only pretended folders in the simulation.
    simulated: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Shares(Arc<Inner>);

type Outcome<T> = Result<T, String>;

impl Shares {
    pub fn new(engine: Shared, simulated: Option<PathBuf>) -> Self {
        Self(Arc::new(Inner { engine, simulated }))
    }

    fn path(&self, share: &Share) -> PathBuf {
        match &self.0.simulated {
            Some(dir) => dir.join(&share.id),
            None => share.path().into(),
        }
    }

    async fn all(&self) -> Vec<Share> {
        self.0.engine.with(|e| e.config().shares.clone()).await
    }

    pub async fn list(&self) -> Vec<Listed> {
        let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        self.all()
            .await
            .into_iter()
            .map(|share| {
                let path = self.path(&share);
                let state = match share::mounted(&table, &share.path()).as_deref() {
                    _ if self.0.simulated.is_some() => "connected",
                    Some("autofs") => "waiting",
                    Some(_) => "connected",
                    None => "off",
                };
                Listed { share, path, state }
            })
            .collect()
    }

    /// Where the folders are.
    pub async fn paths(&self) -> Vec<PathBuf> {
        let all = self.all().await;
        all.iter().map(|share| self.path(share)).collect()
    }

    /// After every start, nothing of it is kept by systemd.
    pub async fn restore(&self, connection: &Connection) {
        let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        for share in self.all().await {
            // They stay when only this service starts again, after an update.
            if self.0.simulated.is_none() && share::mounted(&table, &share.path()).is_none() {
                if let Err(e) = attach(connection, &share).await {
                    tracing::warn!("the shared folder {} is missing: {e}", share.id);
                }
            }
        }
    }

    /// The deck switches off. The folders disappear at once, what still has to
    /// be written gets a few seconds.
    pub async fn leave(&self) {
        let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        let mut work = tokio::task::JoinSet::new();
        for share in self.all().await {
            let state = share::mounted(&table, &share.path());
            if self.0.simulated.is_none() && state.is_some_and(|kind| kind != "autofs") {
                work.spawn_blocking(move || {
                    let_go(&share.path()).map_err(|e| format!("{}: {e}", share.id))
                });
            }
        }
        let all = async {
            while let Some(done) = work.join_next().await {
                match done {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => tracing::warn!("{e}"),
                    Err(e) => tracing::warn!("{e}"),
                }
            }
        };
        // logind does not wait any longer than this.
        if tokio::time::timeout(PATIENCE, all).await.is_err() {
            tracing::warn!("a shared folder does not answer any more");
        }
    }

    /// Tries the folder once and keeps it if that works. Returns its id.
    pub async fn add(
        &self,
        connection: &Connection,
        wish: Wish,
        source: Source,
        uid: Option<u32>,
    ) -> Result<String, ApiError> {
        let shares = self.all().await;
        let uid = uid.unwrap_or(0);
        let share = Share {
            id: Share::id_for(&wish.name, &shares),
            host: wish.host.trim().to_owned(),
            name: wish.name.trim().trim_matches(['/', '\\']).to_owned(),
            user: wish.user.trim().to_owned(),
            uid: owner(uid),
            gid: group_of(owner(uid)),
        };
        share.validate()?;
        if shares
            .iter()
            .any(|s| s.host.eq_ignore_ascii_case(&share.host) && s.name == share.name)
        {
            return Err(ApiError::Failed("this folder is already there".into()));
        }
        let secret = share::credentials(&share.user, &wish.password)?;
        let entry = self.begin(&share, true, source, uid, None).await?;
        let done = if let Some(dir) = &self.0.simulated {
            pretend(dir, &share)
        } else {
            self.connect(connection, &share, secret).await
        };
        let done = match done {
            Ok(()) => {
                let kept = share.clone();
                self.0
                    .engine
                    .with(move |e| e.keep_share(kept, true))
                    .await
                    .map_err(|e| e.to_string())
            }
            Err(e) => Err(e),
        };
        if done.is_err() && self.0.simulated.is_none() {
            let _ = std::fs::remove_file(secret_file(&share));
        }
        self.finish(entry, done).await?;
        Ok(share.id)
    }

    async fn connect(&self, connection: &Connection, share: &Share, secret: String) -> Outcome<()> {
        {
            let share = share.clone();
            tokio::task::spawn_blocking(move || {
                reachable(&share.host)?;
                keep_secret(&share, &secret)?;
                // Once directly, because only then the reason comes back.
                run(&["mkdir", "-p", "--", &share.path()])?;
                let options = share.options(&secret_file(&share).to_string_lossy());
                let what = ["mount", "-t", "cifs", "-o", &options, "--"];
                run(&[&what[..], &[&share.source(), &share.path()]].concat())
                    .map_err(|text| share::explain(&text))?;
                run(&["umount", "--", &share.path()])
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()))?;
        }
        attach(connection, share).await
    }

    /// Lets go of a folder and forgets its password.
    pub async fn remove(
        &self,
        connection: &Connection,
        id: &str,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        let share = self
            .all()
            .await
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| ApiError::NotFound(format!("no shared folder {id}")))?;
        let entry = self
            .begin(&share, false, source, uid.unwrap_or(0), undo_of)
            .await?;
        if self.0.simulated.is_none() {
            for kind in ["automount", "mount"] {
                // It may not be there at all.
                if let Err(e) =
                    systemd(connection, "StopUnit", &(share.unit(kind), "replace")).await
                {
                    tracing::debug!("{e}");
                }
            }
            let _ = std::fs::remove_file(secret_file(&share));
        }
        let done = self
            .0
            .engine
            .with(move |e| e.keep_share(share, false))
            .await
            .map_err(|e| e.to_string());
        self.finish(entry, done).await?;
        Ok(entry)
    }

    async fn begin(
        &self,
        share: &Share,
        connected: bool,
        source: Source,
        uid: u32,
        undo_of: Option<i64>,
    ) -> Result<i64, ApiError> {
        let state = share.state(connected);
        Ok(self
            .0
            .engine
            .with(move |e| e.begin_share(state, source, Some(uid), undo_of))
            .await?)
    }

    async fn finish(&self, entry: i64, done: Outcome<()>) -> Result<(), ApiError> {
        let fault = done.clone().err();
        self.0
            .engine
            .with(move |e| e.finish_app(entry, fault.as_deref()))
            .await?;
        done.map_err(ApiError::Failed)
    }
}

fn secret_file(share: &Share) -> PathBuf {
    Path::new(CREDENTIALS).join(&share.id)
}

/// Only for root. The umask of the service sees to that.
fn keep_secret(share: &Share, secret: &str) -> Outcome<()> {
    if share.user.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(CREDENTIALS).map_err(|e| format!("{CREDENTIALS}: {e}"))?;
    write_atomically(&secret_file(share), secret.as_bytes()).map_err(|e| e.to_string())
}

/// mount would try for minutes.
fn reachable(host: &str) -> Outcome<()> {
    let unreachable = || "unreachable".to_owned();
    (host, SMB)
        .to_socket_addrs()
        .map_err(|_| unreachable())?
        .find_map(|address| TcpStream::connect_timeout(&address, Duration::from_secs(4)).ok())
        .map(|_| ())
        .ok_or_else(unreachable)
}

/// Without a network, `umount` waits in vain. By then the folder is out of the
/// way, and as a unit of its own it is stopped after two seconds.
fn let_go(path: &str) -> Outcome<()> {
    let done = Command::new("systemd-run")
        .env_remove("NOTIFY_SOCKET")
        .args(["--quiet", "--wait", "--collect"])
        .args(["--property=TimeoutStopSec=2", "--"])
        .args(["umount", "--lazy", "--", path])
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("systemd-run: {e}"))?;
    done.success()
        .then_some(())
        .ok_or_else(|| "umount did not work".to_owned())
}

/// Fixed commands outside of the daemon, which may not mount anything itself.
fn run(command: &[&str]) -> Outcome<()> {
    let output = Command::new("systemd-run")
        // Only the daemon itself reports to systemd.
        .env_remove("NOTIFY_SOCKET")
        .args(["--quiet", "--wait", "--pipe", "--collect"])
        .args([
            "--property=RuntimeMaxSec=40",
            "--setenv=LC_ALL=C.UTF-8",
            "--",
        ])
        .args(command)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("systemd-run: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

async fn systemd<B>(connection: &Connection, method: &str, body: &B) -> Outcome<()>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    connection
        .call_method(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            method,
            body,
        )
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Lets systemd mount the folder as soon as somebody looks at it.
async fn attach(connection: &Connection, share: &Share) -> Outcome<()> {
    let options = share.options(&secret_file(share).to_string_lossy());
    let title = format!("Shared folder {} for Pi-Deck", share.id);
    let automount = [
        ("Description", Value::from(title.as_str())),
        ("TimeoutIdleUSec", Value::from(IDLE)),
    ];
    let mount = [
        ("Description", Value::from(title.as_str())),
        ("What", Value::from(share.source())),
        ("Type", Value::from("cifs")),
        ("Options", Value::from(options)),
        ("TimeoutUSec", Value::from(25_000_000_u64)),
        // Otherwise the memory of a failure would be in the way next time.
        ("CollectMode", Value::from("inactive-or-failed")),
    ];
    let others = [(share.unit("mount"), &mount[..])];
    systemd(
        connection,
        "StartTransientUnit",
        &(
            share.unit("automount"),
            "replace",
            &automount[..],
            &others[..],
        ),
    )
    .await
}

/// Whoever uses `sudo` wants the files to belong to the person at the deck.
fn owner(uid: u32) -> u32 {
    let accounts = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    if uid == 0 {
        first_person(&accounts).unwrap_or(0)
    } else {
        uid
    }
}

/// The first account that is no part of the system.
fn first_person(accounts: &str) -> Option<u32> {
    accounts
        .lines()
        .filter_map(|line| line.split(':').nth(2)?.parse::<u32>().ok())
        .filter(|uid| (1000..60_000).contains(uid))
        .min()
}

fn group_of(uid: u32) -> u32 {
    std::fs::read_to_string("/etc/passwd")
        .unwrap_or_default()
        .lines()
        .find_map(|line| {
            let mut parts = line.split(':').skip(2);
            (parts.next()?.parse() == Ok(uid)).then(|| parts.next()?.parse().ok())?
        })
        .unwrap_or(uid)
}

/// A folder with a few files for the simulation.
fn pretend(dir: &Path, share: &Share) -> Outcome<()> {
    if share.host.contains("missing") {
        return Err("unreachable".into());
    }
    let folder = dir.join(&share.id);
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder.join("Pictures"))?;
        std::fs::write(folder.join("Read me.txt"), "Only a simulation.\n")?;
        std::fs::write(folder.join("Example.iso"), vec![0; 300_000])
    };
    write().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_acts_for_the_person_at_the_deck() {
        let accounts = "root:x:0:0:root:/root:/bin/bash\nnobody:x:65534:65534::/:/bin/false\n\
            guest:x:1001:1001::/home/guest:/bin/bash\ndeck:x:1000:1000::/home/deck:/bin/bash\n";
        assert_eq!(first_person(accounts), Some(1000));
        assert_eq!(first_person("root:x:0:0::/root:/bin/sh\n"), None);
        assert_eq!(owner(1001), 1001);
    }
}
