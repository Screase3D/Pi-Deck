//! Ties readings, fan, profiles and journal together. The daemon calls `tick`
//! once a second and forwards requests from clients.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use crate::alert::{Alert, Alerts};
use crate::board::{Board, ClockControl, FanDevice, Sensors, SlowReading};
use crate::boot::BootConfig;
use crate::catalog::{AppState, Versions};
use crate::curve::FanController;
use crate::health::{self, Finding, Hidden, Situation};
use crate::host::Host;
use crate::journal::{Entry, Journal, Status};
use crate::programs::Bundle;
use crate::selftest::FanStep;
use crate::services::{ServiceState, Services, SystemFacts};
use crate::setting::Source;
use crate::share::{Share, ShareState};
use crate::snapshot::{Cpu, Fan, HistoryPoint, Machine, Power, SCHEMA};
use crate::store::{Config, Store};
use crate::trial::{BootStatus, Restart, Trials, Vital};
use crate::tuner::Limits;
use crate::tweak::{TweakState, Tweaks};
use crate::{Error, FanCurve, FanSetting, Profile, Result, Setting, Snapshot, VERSION, now_ms};

/// Ten minutes at one reading per second.
const HISTORY_LENGTH: usize = 600;
/// Ticks between slow readings while somebody is watching, and otherwise.
const SLOW_EVERY_WATCHED: u32 = 2;
const SLOW_EVERY_IDLE: u32 = 10;
/// A client counts as watching for this many ticks after its last request.
const WATCH_TICKS: u32 = 10;
/// Longer than any step of the self test.
const HOLD_TICKS: u32 = 12;

/// The parts of the board the engine drives itself.
struct Hardware {
    sensors: Box<dyn Sensors>,
    fan: Box<dyn FanDevice>,
    clock: Box<dyn ClockControl>,
    simulated: bool,
}

pub struct Engine {
    board: Hardware,
    trials: Trials,
    /// The clock is free for a stress test, whatever the profile says.
    unleashed: bool,
    machine: Machine,
    store: Store,
    config: Config,
    journal: Journal,
    alerts: Alerts,
    services: Arc<dyn Services>,
    host: Arc<dyn Host>,
    tweaks: Arc<dyn Tweaks>,
    controller: FanController,
    history: VecDeque<HistoryPoint>,
    snapshot: Snapshot,
    slow: SlowReading,
    slow_due: u32,
    watched: u32,
    fan_fault_logged: bool,
    /// A speed for a moment and the ticks that are left, for the self test.
    fan_held: Option<(u8, u32)>,
}

impl Engine {
    /// Opens the state in `directory`, rolls back interrupted changes and
    /// applies the saved settings.
    pub fn open(board: Board, directory: &Path) -> Result<Self> {
        let journal = Journal::open(&directory.join("journal.db"))?;
        Self::start(board, directory, journal)
    }

    fn start(board: Board, directory: &Path, journal: Journal) -> Result<Self> {
        let store = Store::new(directory);
        let config = store.load();
        let machine = board.sensors.machine();
        let trials = Trials::open(board.boot, board.stress, directory);
        let mut engine = Self {
            board: Hardware {
                sensors: board.sensors,
                fan: board.fan,
                clock: board.clock,
                simulated: board.simulated,
            },
            trials,
            unleashed: false,
            machine,
            store,
            config,
            journal,
            alerts: Alerts::open(directory),
            services: board.services,
            host: board.host,
            tweaks: board.tweaks,
            controller: FanController::default(),
            history: VecDeque::with_capacity(HISTORY_LENGTH),
            snapshot: Snapshot::default(),
            slow: SlowReading::default(),
            slow_due: 0,
            watched: 0,
            fan_fault_logged: false,
            fan_held: None,
        };
        engine.recover()?;
        // The kernel forgets the clock limit on every boot.
        if let Err(e) = engine.apply(&Setting::Profile(engine.config.profile)) {
            tracing::warn!("profile not applied: {e}");
        }
        engine.tick();
        Ok(engine)
    }

    /// A pending entry means the machine went down in the middle of a change.
    fn recover(&mut self) -> Result<()> {
        for entry in self.journal.pending()? {
            if let Setting::Version(target) = &entry.after {
                if target == VERSION {
                    self.journal.finish(entry.id, Status::Applied, None)?;
                } else {
                    let message = format!("version {VERSION} is still running");
                    self.journal
                        .finish(entry.id, Status::Failed, Some(&message))?;
                }
                continue;
            }
            if matches!(
                entry.after,
                Setting::App(_) | Setting::Programs(_) | Setting::Packages(_)
            ) {
                // apt finishes or repairs itself, the list shows what is there.
                self.journal.finish(entry.id, Status::Interrupted, None)?;
                continue;
            }
            tracing::warn!("rolling back interrupted change {}", entry.id);
            self.remember(&entry.before);
            self.store.save(&self.config)?;
            match entry.before {
                Setting::Boot(before) => self.trials.commit(before)?,
                // The daemon has to come up even if one of them fails.
                before @ (Setting::Service(_)
                | Setting::Tweak(_)
                | Setting::Hostname(_)
                | Setting::Timezone(_)
                | Setting::Language(_)
                | Setting::Keyboard(_)
                | Setting::WifiCountry(_)
                | Setting::Ssh(_)
                | Setting::Session(_)
                | Setting::Autologin(_)) => {
                    if let Err(e) = self.apply(&before) {
                        tracing::warn!("{} not restored: {e}", before.key());
                    }
                }
                _ => {}
            }
            self.journal.finish(entry.id, Status::Interrupted, None)?;
        }
        Ok(())
    }

    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Latest readings. Asking for them keeps the slow sensors awake.
    pub fn snapshot(&mut self) -> &Snapshot {
        self.watched = WATCH_TICKS;
        self.slow_due = self.slow_due.min(SLOW_EVERY_WATCHED);
        &self.snapshot
    }

    /// History with at most `points` entries, evenly spaced.
    pub fn history(&self, points: usize) -> Vec<HistoryPoint> {
        let points = points.clamp(2, HISTORY_LENGTH);
        let step = self.history.len().div_ceil(points).max(1);
        // Counted from the end, so that the newest reading is always included.
        let mut picked: Vec<_> = self.history.iter().rev().step_by(step).copied().collect();
        picked.reverse();
        picked
    }

    pub fn active_curve(&self) -> FanCurve {
        match &self.config.fan {
            FanSetting::Custom { curve } => curve.clone(),
            FanSetting::FollowProfile | FanSetting::Firmware => self.config.profile.curve(),
        }
    }

    /// Reads everything, drives the fan and looks after tests and trials.
    /// Something if the deck has to restart now.
    pub fn tick(&mut self) -> Option<Restart> {
        let reading = self.board.sensors.read();
        if self.slow_due == 0 || self.trials.testing() {
            self.slow = self.board.sensors.read_slow();
            self.slow_due = if self.watched > 0 {
                SLOW_EVERY_WATCHED
            } else {
                SLOW_EVERY_IDLE
            };
        }
        self.slow_due = self.slow_due.saturating_sub(1);
        self.watched = self.watched.saturating_sub(1);

        self.drive_fan(reading.temp_c);

        let mhz = |khz: u32| khz / 1000;
        let pmic = self.slow.pmic;
        let base_w = self.config.base_watts;
        self.snapshot = Snapshot {
            schema: SCHEMA,
            time: now_ms(),
            uptime_s: reading.uptime_s,
            cpu: Cpu {
                usage: reading.cpu_usage,
                cores: reading.core_usage,
                mhz: reading.cpu_khz.map(mhz),
                limit_mhz: self.board.clock.limit_khz().map(mhz),
                max_mhz: self.board.clock.range().map(|r| mhz(r.max_khz)),
            },
            gpu_usage: reading.gpu_usage,
            temp_c: reading.temp_c,
            fan: Fan {
                present: self.board.fan.present(),
                percent: self.board.fan.speed(),
                rpm: self.board.fan.rpm(),
            },
            power: Power {
                input_v: pmic.and_then(|p| p.input_v),
                cpu_w: pmic.map(|p| p.cpu_w),
                ram_w: pmic.map(|p| p.ram_w),
                board_w: pmic.map(|p| p.other_w),
                base_w,
                total_w: pmic.map(|p| p.cpu_w + p.ram_w + p.other_w + base_w),
            },
            throttle: self.slow.throttle,
            memory: reading.memory,
            disk: self.slow.disk,
            ssd: self.slow.ssd.clone(),
            profile: self.config.profile.name().into(),
            simulated: self.board.simulated,
        };
        if self.history.len() == HISTORY_LENGTH {
            self.history.pop_front();
        }
        self.history.push_back(HistoryPoint {
            time: self.snapshot.time,
            cpu: self.snapshot.cpu.usage,
            temp_c: self.snapshot.temp_c,
            total_w: self.snapshot.power.total_w,
            input_v: self.snapshot.power.input_v,
        });
        // A stress test is supposed to get hot.
        if !self.trials.testing() {
            self.alerts.tick(
                self.snapshot.time,
                self.config.warn_temp,
                self.snapshot.temp_c,
                self.snapshot.throttle,
            );
        }
        self.attend_trials()
    }

    /// Alerts since the last call.
    pub fn take_alerts(&mut self) -> Vec<Alert> {
        self.alerts.take()
    }

    pub fn tweaks(&self) -> Arc<dyn Tweaks> {
        self.tweaks.clone()
    }

    pub fn services(&self) -> Arc<dyn Services> {
        self.services.clone()
    }

    pub fn host(&self) -> Arc<dyn Host> {
        self.host.clone()
    }

    /// Compares readings, settings and facts with what a healthy deck shows.
    pub fn check_health(&self, facts: &SystemFacts) -> Vec<Finding> {
        health::check(&Situation {
            snapshot: &self.snapshot,
            config: &self.config,
            boot: self.trials.saved(),
            alerts: &self.alerts(),
            facts,
        })
    }

    /// Earlier alerts, oldest first.
    pub fn alerts(&self) -> Vec<Alert> {
        self.alerts.past().copied().collect()
    }

    fn attend_trials(&mut self) -> Option<Restart> {
        let restart = self.trials.tick(Vital {
            temp_c: self.snapshot.temp_c,
            throttle: self.snapshot.throttle,
        });
        let testing = self.trials.testing();
        if testing != self.unleashed {
            self.unleashed = testing;
            // A test below the full clock would prove nothing.
            let profile = if testing {
                Profile::Turbo
            } else {
                self.config.profile
            };
            if let Err(e) = self.apply_profile(profile) {
                tracing::warn!("profile not applied: {e}");
            }
        }
        restart
    }

    pub fn boot_status(&self) -> BootStatus {
        self.trials.status()
    }

    /// Plans a single start with new settings.
    pub fn try_boot(&mut self, config: BootConfig) -> Result<()> {
        self.trials.try_out(config)
    }

    pub fn search_clock(&mut self, limits: Limits) -> Result<()> {
        self.trials.search(limits)
    }

    pub fn start_stress(&mut self, seconds: u32) -> Result<()> {
        self.trials.start_test(seconds)
    }

    /// Ends a trial, a search and a test.
    pub fn cancel_trial(&mut self) -> Result<()> {
        let result = self.trials.cancel();
        self.attend_trials();
        result
    }

    /// Whether taking this over needs a trial start first.
    pub fn needs_trial(&self, setting: &Setting) -> Option<BootConfig> {
        match setting {
            Setting::Boot(config) if !self.trials.may_save(config) => Some(*config),
            _ => None,
        }
    }

    /// Holds the fan at a speed, whatever the curve says. Ends by itself after
    /// a few seconds, or at once with `None`.
    pub fn hold_fan(&mut self, percent: Option<u8>) {
        self.fan_held = percent.map(|p| (p.min(100), HOLD_TICKS));
        self.drive_fan(self.snapshot.temp_c);
        if percent.is_none() {
            self.let_fan_go();
        }
    }

    /// Whoever had the fan before gets it back.
    fn let_fan_go(&mut self) {
        self.fan_held = None;
        self.controller.reset();
        if self.board.fan.present() && self.config.fan == FanSetting::Firmware {
            if let Err(e) = self.board.fan.release(self.snapshot.temp_c) {
                tracing::error!("cannot release the fan: {e}");
            }
        }
    }

    /// Speed of the fan in percent and its turns, read right now.
    pub fn fan_now(&self) -> FanStep {
        FanStep {
            percent: self.board.fan.speed(),
            rpm: self.board.fan.rpm(),
        }
    }

    /// Whether the processor obeys this profile. `None` without control.
    pub fn follows(&self, profile: Profile) -> Option<bool> {
        let range = self.board.clock.range()?;
        Some(self.board.clock.limit_khz()? == profile.limit_khz(range))
    }

    pub fn journal_is_sound(&self) -> bool {
        self.journal.is_sound()
    }

    fn drive_fan(&mut self, temp: Option<f32>) {
        if !self.board.fan.present() {
            return;
        }
        let held = match self.fan_held {
            Some((_, 0)) => {
                self.let_fan_go();
                None
            }
            Some((speed, left)) => {
                self.fan_held = Some((speed, left - 1));
                Some(speed)
            }
            None => None,
        };
        if held.is_none() && self.config.fan == FanSetting::Firmware {
            return;
        }
        let speed = match held {
            Some(speed) => speed,
            None => self.controller.step(&self.active_curve(), temp),
        };
        // The thermal governor of the kernel may have moved the fan meanwhile.
        if self.board.fan.speed() == Some(speed) {
            return;
        }
        match self.board.fan.set_speed(speed) {
            Ok(()) => self.fan_fault_logged = false,
            Err(e) if !self.fan_fault_logged => {
                tracing::error!("cannot drive the fan: {e}");
                self.fan_fault_logged = true;
            }
            Err(_) => {}
        }
    }

    /// Hands the fan back to the kernel. Call before the daemon ends.
    pub fn release(&mut self) {
        if let Err(e) = self.board.fan.release(self.snapshot.temp_c) {
            tracing::error!("cannot release the fan: {e}");
        }
    }

    fn current(&self, setting: &Setting) -> Setting {
        match setting {
            Setting::Profile(_) => Setting::Profile(self.config.profile),
            Setting::Fan(_) => Setting::Fan(self.config.fan.clone()),
            Setting::BaseWatts(_) => Setting::BaseWatts(self.config.base_watts),
            Setting::UpdateChannel(_) => Setting::UpdateChannel(self.config.update_channel),
            Setting::UpdateCheck(_) => Setting::UpdateCheck(self.config.update_check),
            Setting::WarnTemp(_) => Setting::WarnTemp(self.config.warn_temp),
            Setting::Assistant(_) => Setting::Assistant(self.config.assistant),
            Setting::Service(wanted) => Setting::Service(ServiceState {
                unit: wanted.unit.clone(),
                enabled: self
                    .services
                    .enabled(&wanted.unit)
                    .unwrap_or(!wanted.enabled),
            }),
            Setting::Tweak(wanted) => Setting::Tweak(TweakState {
                id: wanted.id,
                on: self.tweaks.state(wanted.id).on,
            }),
            Setting::Hide(wanted) => Setting::Hide(Hidden {
                id: wanted.id.clone(),
                from: self.config.hidden.get(&wanted.id).copied(),
            }),
            Setting::Hostname(_) => Setting::Hostname(self.host.state().hostname),
            Setting::Timezone(_) => Setting::Timezone(self.host.state().timezone),
            Setting::Language(_) => Setting::Language(self.host.state().language),
            Setting::Keyboard(_) => Setting::Keyboard(self.host.state().keyboard),
            Setting::WifiCountry(_) => {
                Setting::WifiCountry(self.host.state().wifi_country.unwrap_or_default())
            }
            Setting::Ssh(wanted) => Setting::Ssh(self.host.state().ssh.unwrap_or(!wanted)),
            Setting::Session(_) => Setting::Session(self.host.state().session.unwrap_or_default()),
            Setting::Autologin(_) => {
                Setting::Autologin(self.host.state().autologin_user.unwrap_or_default())
            }
            Setting::Boot(_) => Setting::Boot(self.trials.saved()),
            Setting::Packages(_) => setting.clone(),
            Setting::Share(share) => Setting::Share(ShareState {
                connected: !share.connected,
                ..share.clone()
            }),
            Setting::App(app) => Setting::App(AppState {
                installed: !app.installed,
                ..app.clone()
            }),
            Setting::Programs(bundle) => Setting::Programs(Bundle {
                installed: !bundle.installed,
                ..bundle.clone()
            }),
            Setting::Version(_) => Setting::Version(VERSION.into()),
        }
    }

    /// Puts a value into the configuration without touching the hardware.
    fn remember(&mut self, setting: &Setting) {
        match setting {
            Setting::Profile(p) => self.config.profile = *p,
            Setting::Fan(f) => self.config.fan = f.clone(),
            Setting::BaseWatts(w) => self.config.base_watts = *w,
            Setting::UpdateChannel(c) => self.config.update_channel = *c,
            Setting::UpdateCheck(on) => self.config.update_check = *on,
            Setting::WarnTemp(limit) => self.config.warn_temp = *limit,
            Setting::Assistant(level) => self.config.assistant = *level,
            Setting::Hide(Hidden { id, from }) => match from {
                Some(from) => {
                    self.config.hidden.insert(id.clone(), *from);
                }
                None => {
                    self.config.hidden.remove(id);
                }
            },
            // Kept elsewhere, not in the settings of the daemon.
            Setting::Service(_)
            | Setting::Tweak(_)
            | Setting::Hostname(_)
            | Setting::Timezone(_)
            | Setting::Language(_)
            | Setting::Keyboard(_)
            | Setting::WifiCountry(_)
            | Setting::Ssh(_)
            | Setting::Session(_)
            | Setting::Autologin(_)
            | Setting::Boot(_)
            | Setting::App(_)
            | Setting::Programs(_)
            | Setting::Packages(_)
            | Setting::Share(_)
            | Setting::Version(_) => {}
        }
    }

    /// Makes the hardware follow a value.
    fn apply(&mut self, setting: &Setting) -> Result<()> {
        match setting {
            Setting::Profile(profile) => self.apply_profile(*profile),
            Setting::Fan(fan) => {
                if !self.board.fan.present() {
                    return Err(Error::Unsupported("no controllable fan found".into()));
                }
                self.controller.reset();
                if *fan == FanSetting::Firmware {
                    self.board.fan.release(self.snapshot.temp_c)?;
                }
                Ok(())
            }
            Setting::BaseWatts(_)
            | Setting::UpdateChannel(_)
            | Setting::UpdateCheck(_)
            | Setting::Assistant(_)
            | Setting::Hide(_)
            | Setting::WarnTemp(_) => Ok(()),
            Setting::Service(service) => self.services.set_enabled(&service.unit, service.enabled),
            Setting::Tweak(wanted) => {
                if wanted.on && !self.tweaks.state(wanted.id).possible {
                    return Err(Error::Unsupported(format!(
                        "there is nothing for {} on this machine",
                        wanted.id.name()
                    )));
                }
                self.tweaks.set(wanted.id, wanted.on)
            }
            Setting::Hostname(name) => self.host.set_hostname(name),
            Setting::Timezone(zone) => self.host.set_timezone(zone),
            Setting::Language(name) => self.host.set_language(name),
            Setting::Keyboard(name) => self.host.set_keyboard(name),
            Setting::WifiCountry(code) => self.host.set_wifi_country(code),
            Setting::Ssh(on) => self.host.set_ssh(*on),
            Setting::Session(id) => self.host.set_session(id),
            Setting::Autologin(user) => self.host.set_autologin(user),
            Setting::Boot(config) => self.trials.commit(*config),
            Setting::App(_) | Setting::Programs(_) | Setting::Packages(_) | Setting::Share(_) => {
                Err(Error::invalid("this needs a job of its own"))
            }
            Setting::Version(_) => Err(Error::invalid("versions change through an update")),
        }
    }

    fn apply_profile(&mut self, profile: Profile) -> Result<()> {
        let clock = &mut self.board.clock;
        let range = clock
            .range()
            .ok_or_else(|| Error::Unsupported("the clock cannot be controlled".into()))?;
        clock.set_limit_khz(profile.limit_khz(range))?;
        let available = clock.governors();
        if let Some(governor) = profile
            .governors()
            .iter()
            .find(|g| available.iter().any(|a| a == *g))
        {
            clock.set_governor(governor)?;
        }
        self.controller.reset();
        Ok(())
    }

    /// Changes a setting. Returns the journal entry, or `None` if the setting
    /// already had this value.
    pub fn change(
        &mut self,
        setting: Setting,
        source: Source,
        uid: Option<u32>,
    ) -> Result<Option<i64>> {
        self.change_as(setting, source, uid, None)
    }

    fn change_as(
        &mut self,
        setting: Setting,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<Option<i64>> {
        setting.validate()?;
        if matches!(
            setting,
            Setting::Version(_)
                | Setting::App(_)
                | Setting::Programs(_)
                | Setting::Packages(_)
                | Setting::Share(_)
        ) {
            return Err(Error::invalid("this needs a job of its own"));
        }
        let setting = match setting {
            Setting::Boot(config) => Setting::Boot(config.normalized()),
            other => other,
        };
        if self.needs_trial(&setting).is_some() {
            return Err(Error::invalid(
                "these settings have to prove themselves in a trial start first",
            ));
        }
        let before = self.current(&setting);
        if before == setting && undo_of.is_none() {
            return Ok(None);
        }
        let id = self
            .journal
            .begin(source, uid, &before, &setting, undo_of)?;
        let result = {
            self.remember(&setting);
            if let Setting::Assistant(_) = setting {
                // Only this user's assistant may act by itself.
                self.config.assistant_user = uid;
            }
            self.store
                .save(&self.config)
                .and_then(|()| self.apply(&setting))
        };
        if let Err(e) = result {
            self.remember(&before);
            if let Err(e) = self.store.save(&self.config) {
                tracing::error!("cannot restore the settings: {e}");
            }
            if let Err(e) = self.apply(&before) {
                tracing::error!("cannot restore the previous state: {e}");
            }
            self.journal
                .finish(id, Status::Failed, Some(&e.to_string()))?;
            return Err(e);
        }
        self.journal.finish(id, Status::Applied, None)?;
        self.show_settings();
        Ok(Some(id))
    }

    /// Lets clients see a change at once instead of after the next tick.
    fn show_settings(&mut self) {
        let base_w = self.config.base_watts;
        let power = &mut self.snapshot.power;
        power.total_w = power.total_w.map(|w| w - power.base_w + base_w);
        power.base_w = base_w;
        self.snapshot.profile = self.config.profile.name().into();
        self.snapshot.cpu.limit_mhz = self.board.clock.limit_khz().map(|khz| khz / 1000);
    }

    pub fn entries(&self, limit: u32) -> Result<Vec<Entry>> {
        self.journal.list(limit.clamp(1, 500))
    }

    /// Checks whether an entry can be taken back and returns it.
    pub fn undoable(&self, id: i64) -> Result<Entry> {
        let entry = self.journal.get(id)?;
        if entry.status != Status::Applied {
            return Err(Error::invalid(format!("entry {id} never took effect")));
        }
        if matches!(entry.after, Setting::Packages(_)) {
            return Err(Error::Unsupported(
                "updates of the system cannot be taken back".into(),
            ));
        }
        if matches!(&entry.after, Setting::Share(share) if !share.connected) {
            return Err(Error::Unsupported(
                "the password is gone, please add the folder again".into(),
            ));
        }
        if entry.undone_by.is_some() {
            return Err(Error::invalid(format!("entry {id} is already undone")));
        }
        Ok(entry)
    }

    /// Brings back the value from before an entry. Not for versions, those
    /// need a package and go through the updater.
    pub fn undo(&mut self, id: i64, source: Source, uid: Option<u32>) -> Result<i64> {
        let entry = self.undoable(id)?;
        self.change_as(entry.before, source, uid, Some(id))?
            .ok_or_else(|| Error::Failed("nothing to undo".into()))
    }

    /// Writes down that an app is about to come or go.
    pub fn begin_app(
        &mut self,
        app: AppState,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64> {
        let after = Setting::App(app);
        let before = self.current(&after);
        self.journal.begin(source, uid, &before, &after, undo_of)
    }

    /// Writes down that programs beyond the catalogue are about to come or go.
    pub fn begin_programs(
        &mut self,
        bundle: Bundle,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64> {
        let after = Setting::Programs(bundle);
        after.validate()?;
        let before = self.current(&after);
        self.journal.begin(source, uid, &before, &after, undo_of)
    }

    /// Services somebody has switched with Pi-Deck.
    pub fn switched_services(&self) -> Vec<String> {
        let mut units: Vec<String> = self
            .journal
            .list(500)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|e| match e.after {
                Setting::Service(service) => Some(service.unit),
                _ => None,
            })
            .collect();
        units.sort_unstable();
        units.dedup();
        units
    }

    /// Writes down which packages of the system are about to change.
    pub fn begin_upgrade(
        &mut self,
        before: Versions,
        after: Versions,
        source: Source,
        uid: Option<u32>,
    ) -> Result<i64> {
        let (before, after) = (Setting::Packages(before), Setting::Packages(after));
        self.journal.begin(source, uid, &before, &after, None)
    }

    /// Writes down that a shared folder is about to come or go.
    pub fn begin_share(
        &mut self,
        share: ShareState,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64> {
        let after = Setting::Share(share);
        let before = self.current(&after);
        self.journal.begin(source, uid, &before, &after, undo_of)
    }

    /// Remembers a shared folder for the next start, or forgets it.
    pub fn keep_share(&mut self, share: Share, wanted: bool) -> Result<()> {
        self.config.shares.retain(|s| s.id != share.id);
        if wanted {
            self.config.shares.push(share);
        }
        self.store.save(&self.config)
    }

    pub fn finish_app(&mut self, entry: i64, fault: Option<&str>) -> Result<()> {
        let status = if fault.is_some() {
            Status::Failed
        } else {
            Status::Applied
        };
        self.journal.finish(entry, status, fault)
    }

    /// Packages that came with an app when Pi-Deck installed it.
    pub fn packages_of(&self, id: &str) -> Option<Vec<String>> {
        self.journal
            .list(500)
            .ok()?
            .into_iter()
            .filter(|e| e.status == Status::Applied)
            .find_map(|e| match e.after {
                Setting::App(app) if app.id == id && app.installed => Some(app.packages),
                _ => None,
            })
    }

    /// Announces the installation of another version. The next start of the
    /// daemon finds the entry and records whether it worked.
    pub fn begin_update(
        &mut self,
        version: &str,
        source: Source,
        uid: Option<u32>,
        undo_of: Option<i64>,
    ) -> Result<i64> {
        let after = Setting::Version(version.into());
        after.validate()?;
        let before = self.current(&after);
        self.journal.begin(source, uid, &before, &after, undo_of)
    }

    pub fn fail_update(&mut self, id: i64, message: &str) -> Result<()> {
        self.journal.finish(id, Status::Failed, Some(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{self, SimHandle};

    struct Bench {
        dir: tempfile::TempDir,
        engine: Engine,
        sim: SimHandle,
    }

    fn bench() -> Bench {
        let dir = tempfile::tempdir().unwrap();
        let (board, sim) = sim::board();
        let engine = Engine::open(board, dir.path()).unwrap();
        Bench { dir, engine, sim }
    }

    impl Bench {
        /// Starts a new engine on the same state, like after a power cut.
        fn restart(self) -> Self {
            drop(self.engine);
            let (board, sim) = sim::board();
            let engine = Engine::open(board, self.dir.path()).unwrap();
            Self {
                dir: self.dir,
                engine,
                sim,
            }
        }
    }

    fn quiet() -> Setting {
        Setting::Profile(Profile::Quiet)
    }

    #[test]
    fn profile_sets_the_clock_and_survives_a_restart() {
        let mut b = bench();
        b.engine.change(quiet(), Source::Cli, None).unwrap();
        assert_eq!(b.sim.lock().limit_khz, 1_800_000);
        let b = b.restart();
        assert_eq!(b.engine.config().profile, Profile::Quiet);
        assert_eq!(b.sim.lock().limit_khz, 1_800_000);
    }

    #[test]
    fn undo_restores_and_can_be_undone() {
        let mut b = bench();
        let id = b
            .engine
            .change(quiet(), Source::Ui, Some(1000))
            .unwrap()
            .unwrap();
        let undo = b.engine.undo(id, Source::Ui, Some(1000)).unwrap();
        assert_eq!(b.engine.config().profile, Profile::Balanced);
        assert_eq!(b.sim.lock().limit_khz, 2_400_000);
        assert!(b.engine.undo(id, Source::Ui, None).is_err());
        b.engine.undo(undo, Source::Ui, None).unwrap();
        assert_eq!(b.engine.config().profile, Profile::Quiet);
        assert_eq!(b.engine.entries(10).unwrap().len(), 3);
    }

    #[test]
    fn hiding_a_finding_can_be_taken_back() {
        let mut b = bench();
        let hide = |from| {
            Setting::Hide(Hidden {
                id: "ssd-slow".into(),
                from,
            })
        };
        let hint = Some(crate::health::Severity::Hint);
        let entry = b.engine.change(hide(hint), Source::Ui, None).unwrap();
        assert!(b.engine.config().hidden.contains_key("ssd-slow"));
        assert_eq!(b.engine.change(hide(hint), Source::Ui, None).unwrap(), None);
        b.engine.undo(entry.unwrap(), Source::Ui, None).unwrap();
        assert!(b.engine.config().hidden.is_empty());
        let odd = Setting::Hide(Hidden {
            id: "\n".into(),
            from: hint,
        });
        assert!(b.engine.change(odd, Source::Ui, None).is_err());
    }

    #[test]
    fn changes_show_up_without_waiting_for_a_tick() {
        let mut b = bench();
        let before = b.engine.snapshot().power.total_w.unwrap();
        b.engine.change(quiet(), Source::Ui, None).unwrap();
        b.engine
            .change(Setting::BaseWatts(5.0), Source::Ui, None)
            .unwrap();
        let now = b.engine.snapshot();
        assert_eq!(now.profile, "quiet");
        assert_eq!(now.cpu.limit_mhz, Some(1800));
        assert!((now.power.total_w.unwrap() - before - 1.0).abs() < 0.001);
    }

    #[test]
    fn same_value_leaves_no_entry() {
        let mut b = bench();
        let same = Setting::Profile(Profile::Balanced);
        assert_eq!(b.engine.change(same, Source::Cli, None).unwrap(), None);
        assert!(b.engine.entries(10).unwrap().is_empty());
    }

    #[test]
    fn failure_brings_back_the_old_value() {
        let mut b = bench();
        b.sim.lock().broken = true;
        assert!(b.engine.change(quiet(), Source::Cli, None).is_err());
        assert_eq!(b.engine.config().profile, Profile::Balanced);
        let entry = &b.engine.entries(1).unwrap()[0];
        assert_eq!(entry.status, Status::Failed);
        assert!(entry.error.as_deref().unwrap().contains("fault"));
        assert!(b.engine.undo(entry.id, Source::Cli, None).is_err());
        let b = b.restart();
        assert_eq!(b.engine.config().profile, Profile::Balanced);
    }

    #[test]
    fn power_cut_in_the_middle_of_a_change_is_rolled_back() {
        let mut b = bench();
        // What `change` has written just before the hardware would follow.
        let before = Setting::Profile(Profile::Balanced);
        b.engine
            .journal
            .begin(Source::Ui, None, &before, &quiet(), None)
            .unwrap();
        b.engine.remember(&quiet());
        b.engine.store.save(&b.engine.config).unwrap();
        let b = b.restart();
        assert_eq!(b.engine.config().profile, Profile::Balanced);
        assert_eq!(b.sim.lock().limit_khz, 2_400_000);
        assert_eq!(b.engine.entries(1).unwrap()[0].status, Status::Interrupted);
        assert!(b.engine.journal.pending().unwrap().is_empty());
    }

    #[test]
    fn start_after_an_update_closes_the_entry() {
        let mut b = bench();
        b.engine
            .begin_update(VERSION, Source::Ui, None, None)
            .unwrap();
        let mut b = b.restart();
        assert_eq!(b.engine.entries(1).unwrap()[0].status, Status::Applied);
        b.engine
            .begin_update("99.0.0", Source::Ui, None, None)
            .unwrap();
        let b = b.restart();
        let entry = &b.engine.entries(1).unwrap()[0];
        assert_eq!(entry.status, Status::Failed);
        assert!(entry.error.as_deref().unwrap().contains(VERSION));
    }

    #[test]
    fn versions_cannot_be_set_directly() {
        let mut b = bench();
        let version = Setting::Version("9.9.9".into());
        assert!(b.engine.change(version, Source::Ai, None).is_err());
    }

    #[test]
    fn fan_follows_the_curve_and_corrects_the_kernel() {
        let mut b = bench();
        b.sim.lock().forced_temp = Some(Some(60.0));
        b.engine.tick();
        b.engine.tick();
        assert_eq!(b.sim.lock().fan, 50);
        b.sim.lock().fan = 10;
        b.engine.tick();
        assert_eq!(b.sim.lock().fan, 50);
        b.sim.lock().forced_temp = Some(None);
        for _ in 0..3 {
            b.engine.tick();
        }
        assert_eq!(b.sim.lock().fan, 100);
    }

    #[test]
    fn profile_brings_its_own_curve_unless_the_user_drew_one() {
        let mut b = bench();
        b.engine.change(quiet(), Source::Ui, None).unwrap();
        assert_eq!(b.engine.active_curve(), FanCurve::quiet());
        let curve = FanCurve::new(&[(30, 40), (70, 100)], 3);
        let custom = Setting::Fan(FanSetting::Custom {
            curve: curve.clone(),
        });
        b.engine.change(custom, Source::Ui, None).unwrap();
        b.engine
            .change(Setting::Profile(Profile::Turbo), Source::Ui, None)
            .unwrap();
        assert_eq!(b.engine.active_curve(), curve);
    }

    #[test]
    fn firmware_mode_and_release_let_go_of_the_fan() {
        let mut b = bench();
        assert!(!b.sim.lock().released);
        b.engine
            .change(Setting::Fan(FanSetting::Firmware), Source::Ui, None)
            .unwrap();
        b.engine.tick();
        assert!(b.sim.lock().released);
        b.engine
            .change(Setting::Fan(FanSetting::FollowProfile), Source::Ui, None)
            .unwrap();
        b.engine.tick();
        assert!(!b.sim.lock().released);
        b.engine.release();
        assert!(b.sim.lock().released);
    }

    #[test]
    fn history_is_thinned_out_and_ends_with_now() {
        let mut b = bench();
        for _ in 0..700 {
            b.engine.tick();
        }
        assert_eq!(b.engine.history.len(), HISTORY_LENGTH);
        let picked = b.engine.history(60);
        assert_eq!(picked.len(), 60);
        assert_eq!(picked.last(), b.engine.history.back());
    }

    #[test]
    fn snapshot_adds_up() {
        let mut b = bench();
        let s = b.engine.snapshot().clone();
        let p = &s.power;
        let sum = p.cpu_w.unwrap() + p.ram_w.unwrap() + p.board_w.unwrap() + p.base_w;
        assert!((p.total_w.unwrap() - sum).abs() < 0.001);
        assert!(s.simulated);
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&json).unwrap(), s);
    }
}
