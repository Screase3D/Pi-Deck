//! Carries out requests, whoever they come from: a remedy the user picked, a
//! suggestion of the assistant or an entry of the journal that is taken back.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pideck_core::assistant::{self, Level, Proposal, Proposals, Request};
use pideck_core::health::Finding;
use pideck_core::setting::Source;
use pideck_core::{Error, OBJECT_PATH, Setting, now_ms};
use serde::Serialize;
use zbus::Connection;
use zbus::object_server::SignalEmitter;

use crate::Shared;
use crate::auth::Action;
use crate::packages::Packages;
use crate::service::{ApiError, AssistantApi, SettingsApi};
use crate::shares::Shares;
use crate::updater::Updater;

/// Result of the last health check.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    /// Milliseconds since the Unix epoch, 0 if there was none yet.
    pub time: u64,
    pub startup_s: Option<f32>,
    pub findings: Vec<Finding>,
}

struct Inner {
    engine: Shared,
    updater: Updater,
    packages: Packages,
    shares: Shares,
    proposals: Mutex<Proposals>,
    report: Mutex<Report>,
}

#[derive(Clone)]
pub struct Hands(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Settings that belong to updates have an action of their own.
pub fn action_for(setting: &Setting) -> Action {
    match setting {
        Setting::UpdateChannel(_) | Setting::UpdateCheck(_) | Setting::Version(_) => Action::Update,
        Setting::Hostname(_)
        | Setting::Timezone(_)
        | Setting::Language(_)
        | Setting::Keyboard(_)
        | Setting::WifiCountry(_)
        | Setting::Ssh(_)
        | Setting::Session(_)
        | Setting::Autologin(_)
        | Setting::Share(_)
        | Setting::Tweak(_)
        | Setting::Service(_) => Action::System,
        _ => Action::Tune,
    }
}

impl Hands {
    pub fn new(engine: Shared, updater: Updater, packages: Packages, shares: Shares) -> Self {
        Self(Arc::new(Inner {
            engine,
            updater,
            packages,
            shares,
            proposals: Mutex::default(),
            report: Mutex::default(),
        }))
    }

    /// What polkit has to allow for this request.
    pub async fn action(&self, request: &Request) -> Result<Action, ApiError> {
        Ok(match request {
            Request::Set { setting } => action_for(setting),
            Request::TryBoot { .. } => Action::Boot,
            Request::Install { .. }
            | Request::Remove { .. }
            | Request::Uninstall { .. }
            | Request::Upgrade
            | Request::Repair
            | Request::AddParts
            | Request::Clean { .. } => Action::Apps,
            Request::Restart { .. } | Request::StressTest { .. } => Action::Tune,
            Request::Undo { entry } => {
                let entry = *entry;
                let before = self.0.engine.with(move |e| e.undoable(entry)).await?.before;
                match &before {
                    Setting::App(_) | Setting::Programs(_) => Action::Apps,
                    Setting::Boot(_) => {
                        let setting = before.clone();
                        let trial = self.0.engine.with(move |e| e.needs_trial(&setting)).await;
                        if trial.is_some() {
                            Action::Boot
                        } else {
                            Action::Tune
                        }
                    }
                    other => action_for(other),
                }
            }
        })
    }

    /// Returns the entry in the journal, if there is one.
    pub async fn run(
        &self,
        connection: &Connection,
        request: Request,
        source: Source,
        uid: Option<u32>,
    ) -> Result<Option<i64>, ApiError> {
        let engine = &self.0.engine;
        let (entry, key) = match request {
            Request::Set { setting } => {
                let key = setting.key();
                let entry = engine.with(move |e| e.change(setting, source, uid)).await?;
                (entry, key)
            }
            Request::TryBoot { config } => {
                self.0.packages.may_restart()?;
                engine.with(move |e| e.try_boot(config)).await?;
                (None, "boot")
            }
            Request::StressTest { seconds } => {
                engine.with(move |e| e.start_stress(seconds)).await?;
                (None, "boot")
            }
            Request::Install { id } => {
                let entry = self.0.packages.change(&id, true, source, uid, None).await?;
                (Some(entry), "app")
            }
            Request::Remove { id } => {
                let entry = self
                    .0
                    .packages
                    .change(&id, false, source, uid, None)
                    .await?;
                (Some(entry), "app")
            }
            Request::Uninstall { ids } => (
                Some(self.0.packages.uninstall(ids, source, uid, None).await?),
                "programs",
            ),
            Request::AddParts => (
                Some(self.0.packages.add_parts(source, uid).await?),
                "programs",
            ),
            Request::Upgrade => (
                Some(self.0.packages.upgrade(source, uid).await?),
                "packages",
            ),
            Request::Repair => (
                Some(self.0.packages.repair(false, source, uid).await?),
                "packages",
            ),
            Request::Clean { what } => {
                (self.0.packages.clean(what, source, uid).await?, "packages")
            }
            Request::Restart { unit } => {
                let services = engine.with(|e| e.services()).await;
                let outcome = tokio::task::spawn_blocking(move || {
                    assistant::check_restart(&unit, &services.failed())?;
                    tracing::info!("starting {unit} again");
                    services.restart(&unit)
                });
                outcome
                    .await
                    .unwrap_or_else(|e| Err(Error::Failed(e.to_string())))?;
                (None, "service")
            }
            Request::Undo { entry: id } => return self.undo(connection, id, source, uid).await,
        };
        settings_changed(connection, key).await;
        Ok(entry)
    }

    async fn undo(
        &self,
        connection: &Connection,
        id: i64,
        source: Source,
        uid: Option<u32>,
    ) -> Result<Option<i64>, ApiError> {
        let engine = &self.0.engine;
        let entry = engine.with(move |e| e.undoable(id)).await?;
        if let Setting::Version(previous) = entry.before {
            let updater = &self.0.updater;
            return updater
                .install_version(previous, source, uid, Some(id))
                .await
                .map(Some);
        }
        if let Setting::App(app) = &entry.before {
            let packages = &self.0.packages;
            return packages
                .change(&app.id, app.installed, source, uid, Some(id))
                .await
                .map(Some);
        }
        if let Setting::Programs(bundle) = &entry.before {
            let packages = &self.0.packages;
            let begun = if bundle.installed {
                packages
                    .restore(bundle.clone(), source, uid, Some(id))
                    .await
            } else {
                packages
                    .uninstall(bundle.ids.clone(), source, uid, Some(id))
                    .await
            };
            return begun.map(Some);
        }
        if let Setting::Share(share) = &entry.before {
            return self
                .0
                .shares
                .remove(connection, &share.id, source, uid, Some(id))
                .await
                .map(Some);
        }
        // Going back to other values than the regular ones is a trial again.
        let before = entry.before.clone();
        if let Some(config) = engine.with(move |e| e.needs_trial(&before)).await {
            self.0.packages.may_restart()?;
            engine.with(move |e| e.try_boot(config)).await?;
            return Ok(None);
        }
        let undo = engine.with(move |e| e.undo(id, source, uid)).await?;
        settings_changed(connection, entry.after.key()).await;
        Ok(Some(undo))
    }

    // ------------------------------------------------------------- assistant

    pub fn proposals(&self) -> Vec<Proposal> {
        lock(&self.0.proposals).list().to_vec()
    }

    pub fn report(&self) -> Report {
        lock(&self.0.report).clone()
    }

    /// Looks for trouble. Asks systemd and the journal, which takes a moment.
    pub async fn check(&self, connection: &Connection) -> Result<Report, ApiError> {
        let services = self.0.engine.with(|e| e.services()).await;
        let tweaks = self.0.engine.with(|e| e.tweaks()).await;
        let packages = self.0.packages.clone();
        let look = move || {
            let mut facts = services.facts();
            facts.missing = packages.missing_parts();
            facts.disorder = packages.disorder();
            let bootloader = tweaks.bootloader();
            facts.cuts_power = bootloader.get("POWER_OFF_ON_HALT").map(|v| v == "1");
            facts
        };
        let facts = tokio::task::spawn_blocking(look)
            .await
            .map_err(|e| ApiError::Failed(e.to_string()))?;
        let startup_s = facts.startup_s;
        let findings = self.0.engine.with(move |e| e.check_health(&facts)).await;
        let report = Report {
            time: now_ms(),
            startup_s,
            findings,
        };
        *lock(&self.0.report) = report.clone();
        self.announce(connection).await;
        Ok(report)
    }

    /// A wish of the assistant. The level decides whether it is refused, waits
    /// for the user or happens right away.
    pub async fn propose(
        &self,
        connection: &Connection,
        request: Request,
        reason: &str,
        uid: Option<u32>,
    ) -> Result<Proposal, ApiError> {
        request.validate()?;
        // Asks for the entry too, so that nonsense never reaches the user.
        self.action(&request).await?;
        let undone = match &request {
            Request::Undo { entry } => {
                let entry = *entry;
                Some(self.0.engine.with(move |e| e.undoable(entry)).await?.before)
            }
            _ => None,
        };
        let (level, trusted) = self
            .0
            .engine
            .with(|e| (e.config().assistant, e.config().assistant_user))
            .await;
        match level {
            Level::Off => {
                return Err(ApiError::NotAuthorized(
                    "the user has switched the assistant off".into(),
                ));
            }
            Level::Read => {
                return Err(ApiError::NotAuthorized(
                    "the user only allows looking, not changing".into(),
                ));
            }
            Level::Ask | Level::Auto => {}
        }
        let at_once = level == Level::Auto
            && uid.is_some()
            && uid == trusted
            && request.harmless(undone.as_ref());
        let proposal = lock(&self.0.proposals).add(request, reason)?;
        if at_once {
            return self.decide(connection, proposal.id, true, uid).await;
        }
        self.announce(connection).await;
        Ok(proposal)
    }

    /// The request behind a waiting suggestion.
    pub fn waiting(&self, id: u32) -> Result<Request, ApiError> {
        lock(&self.0.proposals)
            .list()
            .iter()
            .find(|p| p.id == id && p.state == assistant::ProposalState::Waiting)
            .map(|p| p.request.clone())
            .ok_or_else(|| ApiError::NotFound(format!("no suggestion {id} is waiting")))
    }

    pub async fn decide(
        &self,
        connection: &Connection,
        id: u32,
        accept: bool,
        uid: Option<u32>,
    ) -> Result<Proposal, ApiError> {
        let proposal = lock(&self.0.proposals).claim(id, accept)?;
        if accept {
            let result = self
                .run(connection, proposal.request, Source::Ai, uid)
                .await
                .map_err(|e| e.message());
            lock(&self.0.proposals).settle(id, &result);
        }
        self.announce(connection).await;
        self.proposals()
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| ApiError::NotFound(format!("no suggestion {id}")))
    }

    async fn announce(&self, connection: &Connection) {
        let send = async {
            let emitter = SignalEmitter::new(connection, OBJECT_PATH)?;
            AssistantApi::changed(&emitter).await
        };
        if let Err(e) = send.await {
            tracing::warn!("cannot announce the assistant: {e}");
        }
    }
}

pub async fn settings_changed(connection: &Connection, key: &str) {
    let send = async {
        let emitter = SignalEmitter::new(connection, OBJECT_PATH)?;
        SettingsApi::changed(&emitter, key).await
    };
    if let Err(e) = send.await {
        tracing::warn!("cannot announce a change: {e}");
    }
}
