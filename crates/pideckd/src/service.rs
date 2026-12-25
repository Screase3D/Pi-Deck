//! D-Bus interfaces. Structured data travels as JSON, so that the interface,
//! the command line and later the MCP server share one format.

use pideck_core::assistant::Request;
use pideck_core::boot::{self, BootConfig};
use pideck_core::selftest::Check;
use pideck_core::setting::Source;
use pideck_core::store::Config;
use pideck_core::tuner::Limits;
use pideck_core::{Error, FanCurve, Setting};
use serde_json::json;
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{Connection, interface};

use crate::Shared;
use crate::auth::{Action, Guard};
use crate::hands::{Hands, action_for};
use crate::packages::Packages;
use crate::selftest::SelfTest;
use crate::shares::Shares;
use crate::updater::Updater;

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "io.github.screase3d.PiDeck1.Error")]
pub enum ApiError {
    #[zbus(error)]
    ZBus(zbus::Error),
    InvalidValue(String),
    NotAuthorized(String),
    NotFound(String),
    Unsupported(String),
    Busy(String),
    /// The packages have to be repaired first.
    Disorder(String),
    Failed(String),
}

impl ApiError {
    pub fn message(&self) -> String {
        match self {
            Self::ZBus(e) => e.to_string(),
            Self::InvalidValue(m)
            | Self::NotAuthorized(m)
            | Self::NotFound(m)
            | Self::Unsupported(m)
            | Self::Busy(m)
            | Self::Disorder(m)
            | Self::Failed(m) => m.clone(),
        }
    }
}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        let message = error.to_string();
        match error {
            Error::Invalid(_) => Self::InvalidValue(message),
            Error::NotFound(_) => Self::NotFound(message),
            Error::Unsupported(_) => Self::Unsupported(message),
            Error::Busy(_) => Self::Busy(message),
            _ => Self::Failed(message),
        }
    }
}

impl From<zbus::fdo::Error> for ApiError {
    fn from(error: zbus::fdo::Error) -> Self {
        Self::ZBus(error.into())
    }
}

fn to_json(value: &impl serde::Serialize) -> Result<String, ApiError> {
    serde_json::to_string(value).map_err(|e| ApiError::Failed(e.to_string()))
}

/// The assistant has an entrance of its own, `Assistant.Propose`, where the
/// level chosen by the user counts.
fn person(source: &str) -> Result<Source, ApiError> {
    match Source::parse(source) {
        Source::Ai => Err(ApiError::NotAuthorized(
            "the assistant can only suggest changes".into(),
        )),
        source => Ok(source),
    }
}

// ---------------------------------------------------------------- readings

pub struct SensorsApi {
    engine: Shared,
}

impl SensorsApi {
    pub fn new(engine: Shared) -> Self {
        Self { engine }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Sensors")]
impl SensorsApi {
    /// Latest readings, see `pideck_core::Snapshot`.
    async fn snapshot(&self) -> Result<String, ApiError> {
        self.engine.with(|e| to_json(e.snapshot())).await
    }

    /// The last ten minutes with at most `points` entries.
    async fn history(&self, points: u32) -> Result<String, ApiError> {
        self.engine
            .with(move |e| to_json(&e.history(points as usize)))
            .await
    }

    /// Earlier alerts, oldest first, see `pideck_core::alert::Alert`.
    async fn alerts(&self) -> Result<String, ApiError> {
        self.engine.with(|e| to_json(&e.alerts())).await
    }

    /// The deck is too hot or gets too little voltage.
    #[zbus(signal)]
    pub async fn alert(emitter: &SignalEmitter<'_>, alert: &str) -> zbus::Result<()>;

    /// Facts about the machine, see `pideck_core::snapshot::Machine`.
    async fn machine(&self) -> Result<String, ApiError> {
        self.engine.with(|e| to_json(e.machine())).await
    }
}

// ---------------------------------------------------------------- settings

pub struct SettingsApi {
    engine: Shared,
    guard: Guard,
}

impl SettingsApi {
    pub fn new(engine: Shared, guard: Guard) -> Self {
        Self { engine, guard }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Settings")]
impl SettingsApi {
    /// All settings plus the fan curve in use and the presets.
    async fn get(&self) -> Result<String, ApiError> {
        self.engine
            .with(|e| {
                // They have an interface of their own.
                let config = Config {
                    shares: Vec::new(),
                    ..e.config().clone()
                };
                to_json(&json!({
                    "config": config,
                    "active_curve": e.active_curve(),
                    "presets": {
                        "quiet": FanCurve::quiet(),
                        "normal": FanCurve::normal(),
                        "cool": FanCurve::cool(),
                    },
                }))
            })
            .await
    }

    /// Changes one setting. `setting` is a JSON object with `key` and `value`,
    /// `source` one of `ui`, `cli` and `ai`. Returns the journal entry or 0 if
    /// nothing had to change.
    async fn set(
        &self,
        setting: String,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<i64, ApiError> {
        let setting: Setting =
            serde_json::from_str(&setting).map_err(|e| ApiError::InvalidValue(e.to_string()))?;
        let source = person(&source)?;
        let action = action_for(&setting);
        let uid = self.guard.check(connection, &header, action).await?;
        let key = setting.key();
        let id = self
            .engine
            .with(move |e| e.change(setting, source, uid))
            .await?;
        if id.is_some() {
            Self::changed(&emitter, key).await?;
        }
        Ok(id.unwrap_or(0))
    }

    /// The computer itself, see `pideck_core::host::HostState`.
    async fn host(&self) -> Result<String, ApiError> {
        let host = self.engine.with(|e| e.host()).await;
        let state = tokio::task::spawn_blocking(move || host.state()).await;
        to_json(&state.map_err(|e| ApiError::Failed(e.to_string()))?)
    }

    /// Switches, services and the bootloader, see `pideck_core::tweak::Overview`.
    async fn tweaks(&self) -> Result<String, ApiError> {
        let tweaks = self.engine.with(|e| e.tweaks()).await;
        let overview = tokio::task::spawn_blocking(move || tweaks.overview()).await;
        to_json(&overview.map_err(|e| ApiError::Failed(e.to_string()))?)
    }

    /// Services that can be switched, see `pideck_core::services::Unit`.
    async fn services(&self) -> Result<String, ApiError> {
        let (services, also) = self
            .engine
            .with(|e| (e.services(), e.switched_services()))
            .await;
        let units = tokio::task::spawn_blocking(move || services.units(&also)).await;
        to_json(&units.map_err(|e| ApiError::Failed(e.to_string()))?)
    }

    async fn timezones(&self) -> Vec<String> {
        self.engine.with(|e| e.host().timezones()).await
    }

    /// Languages the system could speak.
    async fn languages(&self) -> Vec<String> {
        self.engine.with(|e| e.host().languages()).await
    }

    #[zbus(signal)]
    pub async fn changed(emitter: &SignalEmitter<'_>, key: &str) -> zbus::Result<()>;
}

// ----------------------------------------------------------------- journal

pub struct JournalApi {
    engine: Shared,
    hands: Hands,
    guard: Guard,
}

impl JournalApi {
    pub fn new(engine: Shared, hands: Hands, guard: Guard) -> Self {
        Self {
            engine,
            hands,
            guard,
        }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Journal")]
impl JournalApi {
    /// Newest entries first, see `pideck_core::journal::Entry`.
    async fn list(&self, limit: u32) -> Result<String, ApiError> {
        self.engine
            .with(move |e| e.entries(limit).map_err(ApiError::from))
            .await
            .and_then(|entries| to_json(&entries))
    }

    /// Brings back the value from before an entry. Returns the new entry, or 0
    /// if the deck restarts for a trial first.
    async fn undo(
        &self,
        id: i64,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let request = Request::Undo { entry: id };
        let action = self.hands.action(&request).await?;
        let uid = self.guard.check(connection, &header, action).await?;
        let entry = self.hands.run(connection, request, source, uid).await?;
        Ok(entry.unwrap_or(0))
    }
}

// -------------------------------------------------------------------- boot

/// Clock, voltage and the other settings of `config.txt`. New values are tried
/// for one start, then kept or dropped.
pub struct BootApi {
    engine: Shared,
    packages: Packages,
    guard: Guard,
}

impl BootApi {
    pub fn new(engine: Shared, packages: Packages, guard: Guard) -> Self {
        Self {
            engine,
            packages,
            guard,
        }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Boot")]
impl BootApi {
    /// See `pideck_core::trial::BootStatus`, plus the highest allowed values.
    async fn status(&self) -> Result<String, ApiError> {
        self.engine
            .with(|e| {
                to_json(&json!({
                    "status": e.boot_status(),
                    "limits": {
                        "arm_mhz": boot::MAX_ARM_MHZ,
                        "gpu_mhz": boot::MAX_GPU_MHZ,
                        "voltage_mv": boot::MAX_VOLTAGE_MV,
                        "stock_arm_mhz": boot::STOCK_ARM_MHZ,
                        "stock_gpu_mhz": boot::STOCK_GPU_MHZ,
                    },
                }))
            })
            .await
    }

    /// Restarts the deck once with these settings, after a few seconds in which
    /// `Cancel` stops it. `config` is a `pideck_core::boot::BootConfig`.
    async fn try_out(
        &self,
        config: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ApiError> {
        let config: BootConfig =
            serde_json::from_str(&config).map_err(|e| ApiError::InvalidValue(e.to_string()))?;
        self.packages.may_restart()?;
        self.guard.check(connection, &header, Action::Boot).await?;
        Ok(self.engine.with(move |e| e.try_boot(config)).await?)
    }

    /// Takes over the settings of the running trial for good.
    async fn keep(
        &self,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<i64, ApiError> {
        let uid = self.guard.check(connection, &header, Action::Tune).await?;
        let source = person(&source)?;
        let id = self
            .engine
            .with(move |e| {
                let trial = e.boot_status().trial.filter(|t| t.running);
                let config = trial
                    .ok_or_else(|| Error::invalid("no trial is running"))?
                    .config;
                e.change(Setting::Boot(config), source, uid)
            })
            .await?;
        let settings = SignalEmitter::new(connection, emitter.path().to_owned())?;
        SettingsApi::changed(&settings, "boot").await?;
        Ok(id.unwrap_or(0))
    }

    /// Ends a trial, a search and a stress test.
    async fn cancel(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ApiError> {
        self.guard.check(connection, &header, Action::Tune).await?;
        Ok(self.engine.with(|e| e.cancel_trial()).await?)
    }

    /// Looks for the highest stable clock. Restarts the deck many times.
    /// `limits` is a `pideck_core::tuner::Limits`.
    async fn search(
        &self,
        limits: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ApiError> {
        let limits: Limits =
            serde_json::from_str(&limits).map_err(|e| ApiError::InvalidValue(e.to_string()))?;
        self.packages.may_restart()?;
        self.guard.check(connection, &header, Action::Boot).await?;
        Ok(self.engine.with(move |e| e.search_clock(limits)).await?)
    }

    /// Runs the stress test with the current settings.
    async fn test(
        &self,
        seconds: u32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ApiError> {
        self.guard.check(connection, &header, Action::Tune).await?;
        Ok(self.engine.with(move |e| e.start_stress(seconds)).await?)
    }
}

// -------------------------------------------------------------------- apps

pub struct AppsApi {
    packages: Packages,
    guard: Guard,
}

impl AppsApi {
    pub fn new(packages: Packages, guard: Guard) -> Self {
        Self { packages, guard }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Apps")]
impl AppsApi {
    /// The catalogue and what of it is installed.
    async fn list(&self) -> Result<String, ApiError> {
        to_json(&self.packages.list().await)
    }

    /// See `packages::Status`.
    async fn status(&self) -> Result<String, ApiError> {
        to_json(&self.packages.status())
    }

    /// How much would be downloaded and installed, see `packages::Preview`.
    async fn preview(&self, id: String) -> Result<String, ApiError> {
        to_json(&self.packages.preview(&id).await?)
    }

    /// Asks for updates of the system, takes a while.
    async fn preview_upgrade(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<String, ApiError> {
        self.guard.check(connection, &header, Action::Tune).await?;
        to_json(&self.packages.preview_upgrade().await?)
    }

    /// What repairing the packages means, see `packages::Repair`.
    async fn preview_repair(&self) -> Result<String, ApiError> {
        to_json(&self.packages.preview_repair().await?)
    }

    /// Finishes installations that were cut off. Cannot be taken back.
    async fn repair(
        &self,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let uid = self.guard.check(connection, &header, Action::Apps).await?;
        self.packages.repair(false, source, uid).await
    }

    /// What could be deleted, see `packages::Leftovers`.
    async fn leftovers(&self) -> Result<String, ApiError> {
        to_json(&self.packages.leftovers().await?)
    }

    /// Programs that could go, see `pideck_core::programs::Item`.
    async fn programs(&self) -> Result<String, ApiError> {
        to_json(&self.packages.programs().await?)
    }

    /// Takes a list of ids and tells what would go along, see
    /// `packages::Removal`.
    async fn preview_removal(&self, ids: String) -> Result<String, ApiError> {
        let ids = serde_json::from_str(&ids).map_err(|e| ApiError::InvalidValue(e.to_string()))?;
        to_json(&self.packages.preview_removal(ids).await?)
    }

    /// Installs all updates of the system. Cannot be taken back.
    async fn upgrade(
        &self,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let uid = self.guard.check(connection, &header, Action::Apps).await?;
        self.packages.upgrade(source, uid).await
    }

    /// Returns the journal entry once the job has begun.
    async fn install(
        &self,
        id: String,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let uid = self.guard.check(connection, &header, Action::Apps).await?;
        self.packages.change(&id, true, source, uid, None).await
    }

    async fn remove(
        &self,
        id: String,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let uid = self.guard.check(connection, &header, Action::Apps).await?;
        self.packages.change(&id, false, source, uid, None).await
    }

    #[zbus(signal)]
    pub async fn status_changed(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
}

// --------------------------------------------------------------- assistant

/// The health check and the suggestions of the assistant.
pub struct SharesApi {
    shares: Shares,
    guard: Guard,
}

impl SharesApi {
    pub fn new(shares: Shares, guard: Guard) -> Self {
        Self { shares, guard }
    }
}

/// Shared folders of other computers.
#[interface(name = "io.github.screase3d.PiDeck1.Shares")]
impl SharesApi {
    /// See `shares::Listed`. Never tells passwords.
    async fn list(&self) -> Result<String, ApiError> {
        to_json(&self.shares.list().await)
    }

    /// Takes `shares::Wish` and returns the id of the folder. Fails with
    /// `password`, `missing`, `unreachable` or a message.
    async fn add(
        &self,
        wish: String,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<String, ApiError> {
        // The error of the parser would quote what it has read.
        let wish = serde_json::from_str(&wish)
            .map_err(|_| ApiError::InvalidValue("not a shared folder".into()))?;
        let source = person(&source)?;
        let uid = self
            .guard
            .check(connection, &header, Action::System)
            .await?;
        let id = self.shares.add(connection, wish, source, uid).await?;
        Self::changed(&emitter).await?;
        Ok(id)
    }

    async fn remove(
        &self,
        id: String,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let uid = self
            .guard
            .check(connection, &header, Action::System)
            .await?;
        let entry = self
            .shares
            .remove(connection, &id, source, uid, None)
            .await?;
        Self::changed(&emitter).await?;
        Ok(entry)
    }

    #[zbus(signal)]
    pub async fn changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

pub struct AssistantApi {
    engine: Shared,
    hands: Hands,
    guard: Guard,
}

impl AssistantApi {
    pub fn new(engine: Shared, hands: Hands, guard: Guard) -> Self {
        Self {
            engine,
            hands,
            guard,
        }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Assistant")]
impl AssistantApi {
    /// The level, all suggestions and the last health check.
    async fn status(&self) -> Result<String, ApiError> {
        let level = self.engine.with(|e| e.config().assistant).await;
        to_json(&json!({
            "level": level,
            "proposals": self.hands.proposals(),
            "report": self.hands.report(),
        }))
    }

    /// Looks for trouble now, see `hands::Report`.
    async fn check(&self, #[zbus(connection)] connection: &Connection) -> Result<String, ApiError> {
        to_json(&self.hands.check(connection).await?)
    }

    /// Entrance for the assistant. `request` is a
    /// `pideck_core::assistant::Request`, `reason` its explanation for the
    /// user. Returns the suggestion.
    async fn propose(
        &self,
        request: String,
        reason: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<String, ApiError> {
        let request: Request =
            serde_json::from_str(&request).map_err(|e| ApiError::InvalidValue(e.to_string()))?;
        let uid = Guard::user(connection, &header).await?;
        to_json(
            &self
                .hands
                .propose(connection, request, &reason, uid)
                .await?,
        )
    }

    /// The user's answer to a suggestion.
    async fn decide(
        &self,
        id: u32,
        accept: bool,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<String, ApiError> {
        let request = self.hands.waiting(id)?;
        let action = if accept {
            self.hands.action(&request).await?
        } else {
            Action::Tune
        };
        let uid = self.guard.check(connection, &header, action).await?;
        to_json(&self.hands.decide(connection, id, accept, uid).await?)
    }

    /// Carries out a remedy the user picked. Returns the journal entry or 0.
    async fn carry_out(
        &self,
        request: String,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let source = person(&source)?;
        let request: Request =
            serde_json::from_str(&request).map_err(|e| ApiError::InvalidValue(e.to_string()))?;
        request.validate()?;
        let action = self.hands.action(&request).await?;
        let uid = self.guard.check(connection, &header, action).await?;
        let entry = self.hands.run(connection, request, source, uid).await?;
        // The list shows at once whether it helped.
        self.hands.check(connection).await?;
        Ok(entry.unwrap_or(0))
    }

    /// Ask for `Status` again.
    #[zbus(signal)]
    pub async fn changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

// --------------------------------------------------------------- self test

pub struct SelfTestApi {
    selftest: SelfTest,
    guard: Guard,
}

impl SelfTestApi {
    pub fn new(selftest: SelfTest, guard: Guard) -> Self {
        Self { selftest, guard }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.SelfTest")]
impl SelfTestApi {
    /// Names of all checks in a sensible order.
    async fn checks(&self) -> Vec<String> {
        Check::ALL.iter().map(|c| c.name().to_owned()).collect()
    }

    /// Carries out one of them, see `pideck_core::selftest::Answer`. Takes up to
    /// half a minute and leaves everything the way it was.
    async fn run(
        &self,
        name: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<String, ApiError> {
        let check = Check::parse(&name)?;
        self.guard.check(connection, &header, Action::Tune).await?;
        to_json(&self.selftest.run(connection, check).await?)
    }
}

// ----------------------------------------------------------------- updates

pub struct UpdatesApi {
    updater: Updater,
    guard: Guard,
}

impl UpdatesApi {
    pub fn new(updater: Updater, guard: Guard) -> Self {
        Self { updater, guard }
    }
}

#[interface(name = "io.github.screase3d.PiDeck1.Updates")]
impl UpdatesApi {
    /// See `updater::Status`.
    async fn status(&self) -> Result<String, ApiError> {
        to_json(&self.updater.status().await)
    }

    /// Asks GitHub for a newer release.
    async fn check(&self) -> Result<String, ApiError> {
        self.updater.check().await?;
        to_json(&self.updater.status().await)
    }

    /// Downloads, verifies and installs the offered release. Returns the
    /// journal entry once the installation has started.
    async fn install(
        &self,
        source: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<i64, ApiError> {
        let uid = self
            .guard
            .check(connection, &header, Action::Update)
            .await?;
        self.updater
            .install_offered(Source::parse(&source), uid)
            .await
    }

    #[zbus(signal)]
    pub async fn status_changed(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;
}
