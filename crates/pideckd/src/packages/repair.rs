//! Finishes installations that were cut off, for example because the deck lost
//! its power. Until that is done, apt refuses everything else.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use pideck_core::catalog::{self, Plan, Versions};
use pideck_core::setting::Source;
use serde::Serialize;

use super::{APT, DPKG_STATUS, Outcome, Packages, Phase, UNIT, blocking, run, trouble};
use crate::service::ApiError;

/// What repairing means, shown before the user agrees.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Repair {
    /// Packages that were left in the middle.
    pub unfinished: Vec<String>,
    #[serde(flatten)]
    pub plan: Plan,
}

const CONFIGURE: [&str; 3] = ["dpkg", "--configure", "-a"];

fn unfinished() -> Vec<String> {
    catalog::unfinished(&std::fs::read_to_string(DPKG_STATUS).unwrap_or_default())
}

/// Before something else is installed or removed.
pub(super) fn finish_begun(report: &dyn Fn(Option<u8>)) {
    if unfinished().is_empty() {
        return;
    }
    tracing::info!("finishing what was cut off before");
    if let Err(e) = run(&CONFIGURE, report) {
        tracing::warn!("dpkg cannot finish: {e}");
    }
}

/// How apt would put everything in order. The names of the packages have no
/// meaning yet, because the first step alone may be enough.
fn plan() -> Outcome<(Repair, Versions, Versions)> {
    let output = Command::new("apt-get")
        .env("LC_ALL", "C")
        .args(["--simulate", "-y", "--fix-broken", "install"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("apt-get: {e}"))?;
    if !output.status.success() {
        return Err(trouble(&output));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let repair = Repair {
        unfinished: unfinished(),
        plan: Plan::parse(&text),
    };
    let (mut before, mut after) = catalog::upgrade_versions(&text);
    let status = std::fs::read_to_string(DPKG_STATUS).unwrap_or_default();
    before.extend(catalog::versions(&status, &repair.plan.remove));
    let same = catalog::versions(&status, &repair.unfinished);
    for (name, version) in same {
        if !repair.plan.remove.contains(&name) {
            after.entry(name.clone()).or_insert(version.clone());
        }
        before.entry(name).or_insert(version);
    }
    Ok((repair, before, after))
}

/// Why nothing can be installed, `None` if everything is fine.
pub fn disorder() -> Option<Vec<String>> {
    let names = unfinished();
    if !names.is_empty() {
        return Some(names);
    }
    let output = Command::new("apt-get")
        .env("LC_ALL", "C")
        .args(["--simulate", "install"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if output.status.success() {
        return None;
    }
    let message = trouble(&output);
    let names = message
        .strip_prefix(catalog::DISORDER)
        .map(|rest| rest.trim_start_matches(": ").to_owned())
        .filter(|rest| !rest.is_empty());
    Some(vec![names.unwrap_or(message)])
}

/// Our own job may have outlived the daemon that has begun it.
fn at_work() -> bool {
    Command::new("systemctl")
        .env_remove("NOTIFY_SOCKET")
        .args(["is-active", "--quiet", UNIT, "pideck-update"])
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

impl Packages {
    pub fn disorder(&self) -> Vec<String> {
        if self.0.simulated.is_some() || self.busy() {
            return Vec::new();
        }
        disorder().unwrap_or_default()
    }

    pub async fn preview_repair(&self) -> Result<Repair, ApiError> {
        if self.0.simulated.is_some() {
            return Ok(Repair {
                unfinished: vec!["man-db".into()],
                ..Repair::default()
            });
        }
        blocking(|| plan().map(|(repair, ..)| repair))
            .await
            .map_err(ApiError::Failed)
    }

    /// Returns the journal entry. `gently` gives up if something would have to
    /// go for it, because nobody was asked.
    pub async fn repair(
        &self,
        gently: bool,
        source: Source,
        uid: Option<u32>,
    ) -> Result<i64, ApiError> {
        self.claim(Phase::Repairing, None)?;
        self.set(|_| {}).await;
        let begun = async {
            let (before, after) = if self.0.simulated.is_some() {
                let one = || Versions::from([("man-db".to_owned(), "2.13.1-1".to_owned())]);
                (one(), one())
            } else {
                let (repair, before, after) = blocking(plan).await?;
                if gently && !repair.plan.remove.is_empty() {
                    return Err(format!("would remove {}", repair.plan.remove.join(", ")));
                }
                (before, after)
            };
            self.0
                .engine
                .with(move |e| e.begin_upgrade(before, after, source, uid))
                .await
                .map_err(|e| e.to_string())
        };
        match begun.await {
            Ok(entry) => {
                let this = self.clone();
                self.follow(entry, "repair", async move {
                    // The first step has already happened by then.
                    this.with_reports(None, |report| {
                        let mut command = APT.to_vec();
                        command.extend([
                            "Dpkg::Options::=--force-confold",
                            "--fix-broken",
                            "install",
                        ]);
                        run(&command, report)
                    })
                    .await
                });
                Ok(entry)
            }
            Err(message) => {
                self.give_up(message.clone()).await;
                Err(ApiError::Failed(message))
            }
        }
    }

    /// After a start: whatever the last one has cut off is finished without
    /// asking, the user had agreed to it. What does not work is not tried at
    /// every start again.
    pub async fn finish_cut_off(self) {
        tokio::time::sleep(Duration::from_secs(20)).await;
        while self.busy() || tokio::task::spawn_blocking(at_work).await.unwrap_or(false) {
            tokio::time::sleep(Duration::from_secs(10)).await;
        }
        let names = unfinished().join(" ");
        let note = self.0.cache.join("unfinished");
        if names.is_empty() {
            forget(&note);
            return;
        }
        if std::fs::read_to_string(&note).is_ok_and(|text| text == names) {
            tracing::warn!("still unfinished: {names}");
            return;
        }
        if let Err(e) = std::fs::write(&note, &names) {
            tracing::warn!("{}: {e}", note.display());
        }
        tracing::info!("was cut off: {names}");
        if let Err(e) = self.repair(true, Source::System, None).await {
            tracing::warn!("the packages stay unfinished: {}", e.message());
        }
    }
}

fn forget(note: &Path) {
    let _ = std::fs::remove_file(note);
}
