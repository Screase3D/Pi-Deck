//! Installs programs beyond the catalogue. Whoever asks gives the exact name of
//! one package of the sources of this system, or of one application of Flathub.

use std::path::Path;
use std::process::{Command, Stdio};

use pideck_core::catalog::{self, Plan};
use pideck_core::programs::{self, Bundle, Pick};
use pideck_core::setting::Source;

use super::{
    Outcome, Packages, Phase, Preview, apt, ask_apt, blocking, failure, plan_install,
    refresh_lists, run,
};
use crate::service::ApiError;

/// What finds its descriptions of programs in the lists of apt. They only come
/// with the next look at the sources.
const DESCRIPTIONS: [&str; 2] = ["appstream", "apt-config-icons"];

/// apt takes an unknown name for a pattern, and then picks whatever fits.
fn exists(name: &str) -> Outcome<bool> {
    let output = Command::new("apt-cache")
        .env("LC_ALL", "C")
        .args(["policy", "--", name])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("apt-cache: {e}"))?;
    Ok(catalog::has_candidate(
        &String::from_utf8_lossy(&output.stdout),
        name,
    ))
}

fn plan(name: &str) -> Outcome<Plan> {
    if !exists(name)? {
        run(&["apt-get", "update", "-qq"], &|_| {})?;
        if !exists(name)? {
            return Err(format!("the sources of this system do not have {name}"));
        }
    }
    plan_install(&[name])
}

/// What new packages take on the disk.
fn unpacked(packages: &[String]) -> u64 {
    if packages.is_empty() {
        return 0;
    }
    Command::new("apt-cache")
        .env("LC_ALL", "C")
        .args(["show", "--no-all-versions", "--"])
        .args(packages)
        .stdin(Stdio::null())
        .output()
        .map_or(0, |o| {
            catalog::unpacked_size(&String::from_utf8_lossy(&o.stdout))
        })
}

/// flatpak and its source, both may be missing on a small system.
pub(super) fn open_flathub(report: &dyn Fn(Option<u8>)) -> Outcome<()> {
    if !Path::new("/usr/bin/flatpak").exists() {
        refresh_lists(report);
        apt("install", &["flatpak"], report)?;
    }
    report(None);
    run(
        &[
            "flatpak",
            "remote-add",
            "--system",
            "--if-not-exists",
            "flathub",
            catalog::FLATHUB,
        ],
        report,
    )
}

/// After `packages` have come.
pub(super) fn settle(packages: &[String], report: &dyn Fn(Option<u8>)) {
    if packages
        .iter()
        .any(|name| DESCRIPTIONS.contains(&name.as_str()))
    {
        report(None);
        if let Err(e) = run(&["apt-get", "update", "-qq"], report) {
            tracing::warn!("the descriptions could not be fetched: {e}");
        }
    }
}

impl Packages {
    pub(super) async fn preview_pick(&self, id: &str) -> Result<Preview, ApiError> {
        let id = id.to_owned();
        let simulated = self.0.simulated.is_some();
        programs::check_wish(&id)?;
        blocking(move || {
            let Ok(Pick::Package(name)) = Pick::parse(&id) else {
                // Only the site knows how large it is.
                return Ok(Preview::default());
            };
            if simulated {
                return Ok(Preview {
                    plan: Plan {
                        install: (0..7).map(|n| format!("simulated-{n}")).collect(),
                        ..Plan::default()
                    },
                    download: 21_000_000,
                    disk: 87_000_000,
                    exact: true,
                });
            }
            let plan = plan(name)?;
            Ok(Preview {
                download: catalog::download_size(&ask_apt(&["--print-uris", "-qq"], &[name])?),
                disk: unpacked(&plan.install),
                plan,
                exact: true,
            })
        })
        .await
        .map_err(failure)
    }

    /// Installs one program in the background. Returns the journal entry.
    pub(super) async fn add(
        &self,
        id: &str,
        source: Source,
        uid: Option<u32>,
    ) -> Result<i64, ApiError> {
        programs::check_wish(id)?;
        self.claim(Phase::Installing, Some(id))?;
        self.set(|_| {}).await;
        let wish = id.to_owned();
        let simulated = self.0.simulated.is_some();
        let bundle = blocking(move || {
            let mut bundle = Bundle {
                ids: vec![wish.clone()],
                installed: true,
                ..Bundle::default()
            };
            match Pick::parse(&wish).map_err(|e| e.to_string())? {
                Pick::Package(name) => {
                    if !simulated {
                        let plan = plan(name)?;
                        if !plan.remove.is_empty() {
                            return Err(format!("would remove {}", plan.remove.join(", ")));
                        }
                        if !plan.install.iter().any(|one| one == name) {
                            return Err(format!("{name} is already installed"));
                        }
                    }
                    bundle.names.push(name.to_owned());
                    // The rest comes and goes with it.
                    bundle.packages.push(name.to_owned());
                }
                Pick::Flatpak(id) => bundle
                    .names
                    .push(id.rsplit('.').next().unwrap_or(id).to_owned()),
                Pick::Group(_) => return Err("not a program".to_owned()),
            }
            Ok(bundle)
        })
        .await;
        match bundle {
            Ok(bundle) => self.move_bundle(bundle, source, uid, None).await,
            Err(message) => Err(self.give_up(message).await),
        }
    }
}
