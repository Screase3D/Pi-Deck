//! Trial starts, the stress test and the search for the highest clock, across
//! restarts of the deck. The state is written down before every restart.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::board::{BootDevice, StressProgress, StressRunner};
use crate::boot::{self, BootConfig};
use crate::snapshot::Throttle;
use crate::store::write_atomically;
use crate::stress::{StressStatus, Verdict};
use crate::tuner::{Limits, Next, Stage, Tuner};
use crate::{Error, Result, now_ms};

/// Seconds between the decision and the restart, enough to stop it.
const RESTART_DELAY: u32 = 8;
/// The firmware slows down from here on, more is never a pass.
const TOO_HOT: f32 = 84.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Trial {
    config: BootConfig,
    /// The start before the trial. Any other one is the trial or comes after.
    armed_in: String,
    /// The start that is the trial.
    running_in: Option<String>,
}

/// How the last trial ended if it was not kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub config: BootConfig,
    pub verdict: Verdict,
    pub time: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// The current start and the settings it came up with.
    boot_id: String,
    running: BootConfig,
    trial: Option<Trial>,
    tuner: Option<Tuner>,
    last: Option<Report>,
    /// Up to 0.4 lines of the user in `config.txt` did not count.
    own_lines: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrialStatus {
    pub config: BootConfig,
    /// `false` until the deck has restarted.
    pub running: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BootStatus {
    /// The machine has settings that can be changed.
    pub available: bool,
    /// What the next regular start uses.
    pub saved: BootConfig,
    /// What this start came up with.
    pub running: BootConfig,
    pub trial: Option<TrialStatus>,
    /// The saved settings differ from the running ones.
    pub restart_needed: bool,
    /// Seconds until the deck restarts by itself.
    pub restart_in: Option<u32>,
    /// Settings in the part of the file that belongs to the user.
    pub foreign: Vec<String>,
    pub small_pages_possible: bool,
    pub test: StressStatus,
    pub tuner: Option<Tuner>,
    pub last: Option<Report>,
}

/// Restart the deck, with the trial settings or the regular ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restart {
    pub trial: bool,
}

/// Readings that decide about a test.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vital {
    pub temp_c: Option<f32>,
    pub throttle: Option<Throttle>,
}

pub struct Trials {
    device: Box<dyn BootDevice>,
    runner: Box<dyn StressRunner>,
    path: PathBuf,
    state: State,
    test: StressStatus,
    /// Seconds that are left and what follows.
    restart: Option<(u32, Restart)>,
    /// Seconds until a search goes on after a start.
    settle: u32,
}

impl Trials {
    /// Finds out what happened since the last time.
    pub fn open(
        device: Box<dyn BootDevice>,
        runner: Box<dyn StressRunner>,
        directory: &Path,
    ) -> Self {
        let path = directory.join("boot.json");
        let state = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| match serde_json::from_str(&text) {
                Ok(state) => Some(state),
                Err(e) => {
                    tracing::warn!("{} is damaged, starting over: {e}", path.display());
                    None
                }
            })
            .unwrap_or_default();
        let settle = device.settle_seconds();
        let mut trials = Self {
            device,
            runner,
            path,
            state,
            test: StressStatus::default(),
            restart: None,
            settle,
        };
        if trials.device.available() {
            trials.resume();
            // After a crash the user gets more time to step in.
            if let Some((seconds, _)) = &mut trials.restart {
                *seconds = settle;
            }
            if let Err(e) = trials.save() {
                tracing::error!("cannot write down the state of the trial: {e}");
            }
        }
        trials
    }

    fn save(&self) -> Result<()> {
        write_atomically(&self.path, &serde_json::to_vec_pretty(&self.state)?)
    }

    fn resume(&mut self) {
        let id = self.device.boot_id();
        let same_start = self.state.boot_id == id;
        self.state.boot_id.clone_from(&id);

        if let Some(trial) = &mut self.state.trial {
            if trial.running_in.is_none() && trial.armed_in != id && self.device.is_trial() {
                tracing::info!("this start tries {:?}", trial.config);
                trial.running_in = Some(id);
                self.state.running = trial.config;
                return;
            }
            let alive = trial.running_in.as_ref() == Some(&id)
                || (trial.running_in.is_none() && trial.armed_in == id);
            if !alive {
                // The regular settings are back, so the trial went down, either
                // on the way up or later on.
                let config = trial.config;
                self.state.running = self.saved();
                self.failed(config, Verdict::Crashed);
            }
            return;
        }
        if !same_start || !self.state.own_lines {
            self.state.running = self.saved();
        }
        self.state.own_lines = true;
    }

    /// A trial is over without being kept.
    fn failed(&mut self, config: BootConfig, verdict: Verdict) {
        tracing::warn!("the trial of {config:?} ended: {verdict:?}");
        self.drop_trial();
        if self.searching() {
            // Give the deck a moment, and the user a chance to stop.
            self.advance(verdict, None);
        } else {
            self.state.last = Some(Report {
                config,
                verdict,
                time: now_ms(),
            });
        }
    }

    fn drop_trial(&mut self) {
        self.state.trial = None;
        if let Err(e) = self.device.remove_trial() {
            tracing::warn!("cannot remove tryboot.txt: {e}");
        }
    }

    pub fn saved(&self) -> BootConfig {
        self.device
            .config()
            .map(|text| boot::parse(&text))
            .unwrap_or_default()
    }

    fn searching(&self) -> bool {
        self.state
            .tuner
            .as_ref()
            .is_some_and(|t| t.stage != Stage::Finished)
    }

    fn trial_runs(&self) -> bool {
        self.state
            .trial
            .as_ref()
            .is_some_and(|t| t.running_in.is_some())
    }

    pub fn status(&self) -> BootStatus {
        let text = self.device.config().unwrap_or_default();
        let saved = boot::parse(&text);
        BootStatus {
            available: self.device.available(),
            saved,
            running: self.state.running,
            trial: self.state.trial.as_ref().map(|t| TrialStatus {
                config: t.config,
                running: t.running_in.is_some(),
            }),
            restart_needed: self.state.trial.is_none() && saved != self.state.running,
            restart_in: self.restart.map(|(seconds, _)| seconds),
            foreign: boot::foreign(&text),
            small_pages_possible: self.device.has_small_pages(),
            test: self.test,
            tuner: self.state.tuner.clone(),
            last: self.state.last.clone(),
        }
    }

    fn require_device(&self) -> Result<()> {
        if self.device.available() {
            Ok(())
        } else {
            Err(Error::Unsupported("no config.txt was found".into()))
        }
    }

    fn require_idle(&self) -> Result<()> {
        if self.searching() {
            return Err(Error::Busy("the search is still running".into()));
        }
        if self.test.running {
            return Err(Error::Busy("a stress test is running".into()));
        }
        if self.restart.is_some() {
            return Err(Error::Busy("the deck is about to restart".into()));
        }
        Ok(())
    }

    /// Prepares `tryboot.txt` and plans the restart.
    fn arm(&mut self, config: BootConfig) -> Result<()> {
        config.validate()?;
        if config.small_pages && !self.device.has_small_pages() {
            return Err(Error::Unsupported("kernel8.img is not installed".into()));
        }
        self.device
            .save_trial(&boot::merge(&self.device.config()?, &config))?;
        self.state.trial = Some(Trial {
            config,
            armed_in: self.device.boot_id(),
            running_in: None,
        });
        self.save()?;
        self.restart = Some((RESTART_DELAY, Restart { trial: true }));
        Ok(())
    }

    /// Starts the deck once with new settings.
    pub fn try_out(&mut self, config: BootConfig) -> Result<()> {
        self.require_device()?;
        self.require_idle()?;
        let config = config.normalized();
        if config == self.state.running && self.state.trial.is_none() {
            return Err(Error::invalid("the deck already runs with these settings"));
        }
        self.state.last = None;
        self.arm(config)
    }

    /// Whether these settings may go into `config.txt` right away: the regular
    /// ones always, everything else only after it has been tried.
    pub fn may_save(&self, config: &BootConfig) -> bool {
        let config = config.normalized();
        config.is_stock()
            || (self.trial_runs()
                && self
                    .state
                    .trial
                    .as_ref()
                    .is_some_and(|t| t.config == config))
    }

    /// Writes `config.txt`. The caller has checked `may_save` and written the
    /// journal.
    pub fn commit(&mut self, config: BootConfig) -> Result<()> {
        self.require_device()?;
        let text = boot::merge(&self.device.config()?, &config);
        self.device.save_config(&text)?;
        self.drop_trial();
        self.restart = None;
        self.state.last = None;
        self.save()
    }

    /// Ends a trial, a search or a test. The running values stay until the next
    /// restart.
    pub fn cancel(&mut self) -> Result<()> {
        self.end_test(Some(Verdict::Cancelled));
        self.restart = None;
        if self.searching() {
            // Keeps the finished steps, they are still true.
            if let Some(tuner) = &mut self.state.tuner {
                tuner.stage = Stage::Finished;
                tuner.best = None;
            }
        }
        if self.state.trial.is_some() {
            self.drop_trial();
        }
        self.save()
    }

    pub fn search(&mut self, limits: Limits) -> Result<()> {
        self.require_device()?;
        self.require_idle()?;
        let running = self.state.running;
        if running.arm_mhz.is_some() || running.voltage_mv > 0 || self.state.trial.is_some() {
            return Err(Error::invalid(
                "the search starts from the regular clock, go back to it first",
            ));
        }
        self.state.tuner = Some(Tuner::new(running, limits)?);
        self.state.last = None;
        self.settle = 0;
        self.save()
    }

    pub fn start_test(&mut self, seconds: u32) -> Result<()> {
        self.require_idle()?;
        if !(10..=3600).contains(&seconds) {
            return Err(Error::invalid("a test lasts 10 seconds to one hour"));
        }
        self.begin_test(seconds)
    }

    fn begin_test(&mut self, seconds: u32) -> Result<()> {
        self.runner.start(seconds, &self.state.running)?;
        self.test = StressStatus {
            running: true,
            seconds,
            ..Default::default()
        };
        Ok(())
    }

    pub fn testing(&self) -> bool {
        self.test.running
    }

    fn end_test(&mut self, verdict: Option<Verdict>) {
        if self.test.running {
            self.runner.stop();
            self.test.running = false;
            self.test.verdict = verdict;
        }
    }

    /// Looks at the running test. Something once it is decided.
    fn judge(&mut self, progress: StressProgress, vital: Vital) -> Option<Verdict> {
        self.test.elapsed = progress.elapsed.min(self.test.seconds);
        self.test.rounds = progress.rounds;
        self.test.errors = progress.errors;
        if let Some(temp) = vital.temp_c {
            self.test.peak_c = Some(self.test.peak_c.map_or(temp, |p| p.max(temp)));
        }
        let throttle = vital.throttle.unwrap_or_default();
        if progress.errors > 0 || progress.ended == Some(false) {
            Some(Verdict::Errors)
        } else if throttle.under_voltage {
            Some(Verdict::LowVoltage)
        } else if throttle.throttled
            || throttle.soft_limit
            || vital.temp_c.is_some_and(|t| t >= TOO_HOT)
        {
            Some(Verdict::TooHot)
        } else if progress.ended == Some(true) {
            Some(Verdict::Passed)
        } else {
            None
        }
    }

    /// Hands a result to the search and does what it asks for.
    fn advance(&mut self, verdict: Verdict, peak_c: Option<f32>) {
        let Some(tuner) = &mut self.state.tuner else {
            return;
        };
        let next = tuner.next(verdict, peak_c);
        tracing::info!("search: {verdict:?}, next: {next:?}");
        match next {
            Next::Try(config, _) => {
                if let Err(e) = self.arm(config) {
                    tracing::error!("cannot go on with the search: {e}");
                    let _ = self.cancel();
                }
            }
            // The values stay a trial until the user keeps them.
            Next::Keep => {}
            Next::GiveUp => {
                if self.trial_runs() {
                    self.restart = Some((RESTART_DELAY, Restart { trial: false }));
                }
                self.drop_trial();
            }
        }
        if let Err(e) = self.save() {
            tracing::error!("cannot write down the search: {e}");
        }
    }

    /// Called once a second.
    pub fn tick(&mut self, vital: Vital) -> Option<Restart> {
        if self.test.running {
            let progress = self.runner.progress();
            if progress.crashed {
                self.test.running = false;
                return Some(Restart { trial: false });
            }
            if let Some(verdict) = self.judge(progress, vital) {
                self.end_test(Some(verdict));
                if self.searching() {
                    self.advance(verdict, self.test.peak_c);
                }
            }
            return None;
        }
        if let Some((seconds, restart)) = self.restart {
            if seconds > 1 {
                self.restart = Some((seconds - 1, restart));
                return None;
            }
            self.restart = None;
            return Some(restart);
        }
        if self.searching() {
            // An armed trial without a planned restart: the daemon was
            // restarted in between.
            if self
                .state
                .trial
                .as_ref()
                .is_some_and(|t| t.running_in.is_none())
            {
                self.restart = Some((RESTART_DELAY, Restart { trial: true }));
            } else if self.settle > 0 {
                self.settle -= 1;
            } else {
                let seconds = self.state.tuner.as_ref().map_or(0, Tuner::seconds);
                if let Err(e) = self.begin_test(seconds) {
                    tracing::error!("cannot start the stress test: {e}");
                    let _ = self.cancel();
                }
            }
        }
        None
    }
}
