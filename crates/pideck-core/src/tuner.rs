//! Finds the highest clock a board can hold. Only decides what to try next,
//! the engine restarts the deck and runs the tests.

use serde::{Deserialize, Serialize};

use crate::boot::{BootConfig, MAX_ARM_MHZ, STOCK_ARM_MHZ};
use crate::stress::Verdict;
use crate::{Error, Result};

const STEP_MHZ: u16 = 100;
const STEP_MV: u8 = 15;
/// Seconds per step while looking for the limit.
pub const SHORT_TEST: u32 = 90;
/// The result has to last longer.
pub const LONG_TEST: u32 = 600;
/// However it goes, the deck does not restart more often than this.
pub const MAX_STARTS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub mhz: u16,
    pub mv: u8,
}

impl Limits {
    pub fn validate(&self) -> Result<()> {
        if !(STOCK_ARM_MHZ + STEP_MHZ..=MAX_ARM_MHZ).contains(&self.mhz) {
            return Err(Error::invalid(format!(
                "the search must end between {} and {MAX_ARM_MHZ} MHz",
                STOCK_ARM_MHZ + STEP_MHZ
            )));
        }
        BootConfig {
            voltage_mv: self.mv,
            ..Default::default()
        }
        .validate()
    }
}

/// One clock that was tried, with the best result.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub mhz: u16,
    pub mv: u8,
    pub verdict: Verdict,
    pub peak_c: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    /// The regular clock without a restart, to see whether the cooling and the
    /// supply are up to it at all.
    Baseline,
    Searching,
    /// The long test of the result.
    Verifying,
    Finished,
}

/// What the engine has to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Restart with these values and test them for this many seconds.
    Try(BootConfig, u32),
    /// The values that are running now are the result.
    Keep,
    /// Nothing better than the regular clock was found.
    GiveUp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tuner {
    /// Settings besides clock and voltage stay as they are.
    pub base: BootConfig,
    pub limits: Limits,
    pub stage: Stage,
    pub mhz: u16,
    pub mv: u8,
    pub best: Option<(u16, u8)>,
    pub steps: Vec<Step>,
    pub starts: u32,
}

impl Tuner {
    pub fn new(base: BootConfig, limits: Limits) -> Result<Self> {
        limits.validate()?;
        Ok(Self {
            base,
            limits,
            stage: Stage::Baseline,
            mhz: STOCK_ARM_MHZ,
            mv: 0,
            best: None,
            steps: Vec::new(),
            starts: 0,
        })
    }

    /// Seconds the current values have to last.
    pub fn seconds(&self) -> u32 {
        if self.stage == Stage::Verifying {
            LONG_TEST
        } else {
            SHORT_TEST
        }
    }

    pub fn config(&self) -> BootConfig {
        BootConfig {
            arm_mhz: Some(self.mhz),
            voltage_mv: self.mv,
            ..self.base
        }
        .normalized()
    }

    fn record(&mut self, verdict: Verdict, peak_c: Option<f32>) {
        let step = Step {
            mhz: self.mhz,
            mv: self.mv,
            verdict,
            peak_c,
        };
        // More voltage or the long test replace an earlier result.
        match self.steps.iter_mut().find(|s| s.mhz == self.mhz) {
            Some(old) => *old = step,
            None => self.steps.push(step),
        }
    }

    fn attempt(&mut self) -> Next {
        if self.starts >= MAX_STARTS {
            self.stage = Stage::Finished;
            return Next::GiveUp;
        }
        self.starts += 1;
        Next::Try(self.config(), self.seconds())
    }

    fn give_up(&mut self) -> Next {
        self.stage = Stage::Finished;
        self.best = None;
        Next::GiveUp
    }

    /// Starts the long test of the best values so far.
    fn verify(&mut self) -> Next {
        match self.best {
            Some((mhz, mv)) => {
                self.stage = Stage::Verifying;
                (self.mhz, self.mv) = (mhz, mv);
                self.attempt()
            }
            None => self.give_up(),
        }
    }

    /// Takes the result of a test.
    pub fn next(&mut self, verdict: Verdict, peak_c: Option<f32>) -> Next {
        self.record(verdict, peak_c);
        match (self.stage, verdict) {
            (Stage::Finished, _) | (_, Verdict::Cancelled) => self.give_up(),
            (Stage::Baseline, Verdict::Passed) => {
                self.stage = Stage::Searching;
                self.mhz += STEP_MHZ;
                self.attempt()
            }
            // Something is wrong already without overclocking.
            (Stage::Baseline, _) => self.give_up(),
            (Stage::Searching, Verdict::Passed) => {
                self.best = Some((self.mhz, self.mv));
                if self.mhz + STEP_MHZ > self.limits.mhz {
                    return self.verify();
                }
                self.mhz += STEP_MHZ;
                self.attempt()
            }
            (Stage::Searching, Verdict::Errors | Verdict::Crashed)
                if self.mv + STEP_MV <= self.limits.mv =>
            {
                self.mv += STEP_MV;
                self.attempt()
            }
            // More voltage would only make heat and draw worse.
            (Stage::Searching, _) => self.verify(),
            (Stage::Verifying, Verdict::Passed) => {
                self.stage = Stage::Finished;
                Next::Keep
            }
            (Stage::Verifying, _) => {
                // The next lower clock keeps the voltage, as a reserve.
                let lower = self.mhz - STEP_MHZ;
                if lower <= STOCK_ARM_MHZ {
                    return self.give_up();
                }
                self.best = Some((lower, self.mv));
                self.verify()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pretend board: stable up to a clock that rises with the voltage.
    struct Silicon {
        mhz: u16,
        gain_per_mv: f32,
        hot_from: u16,
        /// The long test fails this much earlier.
        slack: u16,
    }

    impl Silicon {
        fn test(&self, config: &BootConfig, seconds: u32) -> Verdict {
            let mhz = config.arm_mhz.unwrap_or(STOCK_ARM_MHZ);
            let mut limit = self.mhz + (f32::from(config.voltage_mv) * self.gain_per_mv) as u16;
            if seconds == LONG_TEST {
                limit -= self.slack;
            }
            if mhz >= self.hot_from {
                Verdict::TooHot
            } else if mhz > limit + 100 {
                Verdict::Crashed
            } else if mhz > limit {
                Verdict::Errors
            } else {
                Verdict::Passed
            }
        }
    }

    const GOOD: Silicon = Silicon {
        mhz: 2700,
        gain_per_mv: 5.0,
        hot_from: 9999,
        slack: 0,
    };

    fn search(board: &Silicon, limits: Limits) -> (Tuner, Option<BootConfig>) {
        let base = BootConfig {
            pcie_gen3: true,
            ..Default::default()
        };
        let mut tuner = Tuner::new(base, limits).unwrap();
        let mut running = base;
        let mut verdict = board.test(&running, SHORT_TEST);
        for _ in 0..100 {
            match tuner.next(verdict, Some(60.0)) {
                Next::Try(config, seconds) => {
                    config.validate().unwrap();
                    assert!(config.voltage_mv <= limits.mv);
                    assert!(config.pcie_gen3, "other settings have to stay");
                    running = config;
                    verdict = board.test(&running, seconds);
                }
                Next::Keep => return (tuner, Some(running)),
                Next::GiveUp => return (tuner, None),
            }
        }
        panic!("the search never ends");
    }

    #[test]
    fn finds_the_limit() {
        let (tuner, found) = search(&GOOD, Limits { mhz: 3200, mv: 30 });
        let found = found.unwrap();
        assert_eq!((found.arm_mhz, found.voltage_mv), (Some(2800), 30));
        assert_eq!(tuner.stage, Stage::Finished);
        let mhz: Vec<_> = tuner.steps.iter().map(|s| s.mhz).collect();
        assert_eq!(mhz, [2400, 2500, 2600, 2700, 2800, 2900]);
        assert_eq!(tuner.steps[4].verdict, Verdict::Passed);
        assert_ne!(tuner.steps[5].verdict, Verdict::Passed);
    }

    #[test]
    fn uses_no_voltage_without_need() {
        let (_, found) = search(&GOOD, Limits { mhz: 2700, mv: 60 });
        let found = found.unwrap();
        assert_eq!((found.arm_mhz, found.voltage_mv), (Some(2700), 0));
    }

    #[test]
    fn stops_when_it_gets_too_hot() {
        let board = Silicon {
            hot_from: 2700,
            ..GOOD
        };
        let (tuner, found) = search(&board, Limits { mhz: 3200, mv: 60 });
        let found = found.unwrap();
        assert_eq!((found.arm_mhz, found.voltage_mv), (Some(2600), 0));
        assert_eq!(tuner.steps.last().unwrap().verdict, Verdict::TooHot);
    }

    #[test]
    fn steps_back_if_the_long_test_fails() {
        let board = Silicon { slack: 150, ..GOOD };
        let (_, found) = search(&board, Limits { mhz: 3200, mv: 0 });
        assert_eq!(found.unwrap().arm_mhz, Some(2500));
    }

    #[test]
    fn gives_up_on_a_board_without_reserve() {
        let board = Silicon { mhz: 2400, ..GOOD };
        assert!(search(&board, Limits { mhz: 3000, mv: 0 }).1.is_none());
        let board = Silicon { mhz: 2300, ..GOOD };
        let (tuner, found) = search(&board, Limits { mhz: 3000, mv: 60 });
        assert!(found.is_none());
        assert_eq!(tuner.starts, 0, "a broken baseline needs no restart");
    }

    #[test]
    fn never_restarts_forever() {
        for mhz in (2300..3300).step_by(50) {
            for slack in [0, 100, 400] {
                let board = Silicon {
                    mhz,
                    slack: slack.min(mhz - 2000),
                    ..GOOD
                };
                let (tuner, _) = search(&board, Limits { mhz: 3200, mv: 60 });
                assert!(tuner.starts <= MAX_STARTS);
            }
        }
    }

    #[test]
    fn survives_being_written_down() {
        let mut tuner = Tuner::new(BootConfig::default(), Limits { mhz: 3000, mv: 45 }).unwrap();
        tuner.next(Verdict::Passed, Some(58.5));
        let text = serde_json::to_string(&tuner).unwrap();
        assert_eq!(serde_json::from_str::<Tuner>(&text).unwrap(), tuner);
    }

    #[test]
    fn refuses_senseless_limits() {
        assert!(Limits { mhz: 2400, mv: 0 }.validate().is_err());
        assert!(Limits { mhz: 3300, mv: 0 }.validate().is_err());
        assert!(Limits { mhz: 2800, mv: 99 }.validate().is_err());
    }
}
