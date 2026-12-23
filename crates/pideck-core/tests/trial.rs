//! Trials and searches across restarts of a simulated deck.

use pideck_core::boot::{self, BootConfig};
use pideck_core::engine::Engine;
use pideck_core::setting::Source;
use pideck_core::sim::{self, SimHandle};
use pideck_core::stress::Verdict;
use pideck_core::tuner::{Limits, Stage};
use pideck_core::{Error, Profile, Setting};

struct Deck {
    dir: tempfile::TempDir,
    engine: Engine,
    sim: SimHandle,
    starts: u32,
}

impl Deck {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (board, sim) = sim::board();
        let engine = Engine::open(board, dir.path()).unwrap();
        Self {
            dir,
            engine,
            sim,
            starts: 0,
        }
    }

    /// The daemon starts again without a restart of the deck.
    fn restart_daemon(&mut self) {
        self.engine = Engine::open(self.sim.board(), self.dir.path()).unwrap();
    }

    fn restart(&mut self, trial: bool) {
        self.starts += 1;
        self.sim.restart(trial);
        self.restart_daemon();
    }

    /// Lets time pass, restarts included.
    fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            if let Some(restart) = self.engine.tick() {
                self.restart(restart.trial);
            }
        }
    }

    fn trial_runs(&self) -> bool {
        self.engine.boot_status().trial.is_some_and(|t| t.running)
    }
}

fn fast(mhz: u16, mv: u8) -> BootConfig {
    BootConfig {
        arm_mhz: Some(mhz),
        voltage_mv: mv,
        ..Default::default()
    }
}

#[test]
fn a_trial_changes_nothing_until_it_is_kept() {
    let mut deck = Deck::new();
    let original = deck.sim.lock().config_txt.clone();
    let keep = Setting::Boot(fast(2700, 0));
    assert!(matches!(
        deck.engine.change(keep.clone(), Source::Ui, None),
        Err(Error::Invalid(_))
    ));

    deck.engine.try_boot(fast(2700, 0)).unwrap();
    assert_eq!(deck.engine.boot_status().restart_in, Some(8));
    deck.run(10);
    assert!(deck.trial_runs());
    assert_eq!(deck.sim.lock().config_txt, original);
    assert_eq!(deck.engine.snapshot().cpu.max_mhz, Some(2700));
    assert!(deck.engine.entries(10).unwrap().is_empty());

    let id = deck.engine.change(keep, Source::Ui, None).unwrap().unwrap();
    let status = deck.engine.boot_status();
    assert!(status.trial.is_none() && !status.restart_needed);
    assert!(deck.sim.lock().tryboot_txt.is_none());
    deck.restart(false);
    assert_eq!(deck.engine.boot_status().running, fast(2700, 0));

    // Back to the regular settings needs no trial, only a restart.
    deck.engine.undo(id, Source::Ui, None).unwrap();
    assert_eq!(deck.sim.lock().config_txt.trim(), original.trim());
    assert!(deck.engine.boot_status().restart_needed);
    deck.restart(false);
    assert!(deck.engine.boot_status().running.is_stock());
    assert!(!deck.engine.boot_status().restart_needed);
}

#[test]
fn a_trial_that_hangs_ends_with_the_old_settings() {
    let mut deck = Deck::new();
    deck.engine.try_boot(fast(3200, 0)).unwrap();
    deck.run(10);
    let status = deck.engine.boot_status();
    assert!(status.trial.is_none() && status.running.is_stock());
    let report = status.last.unwrap();
    assert_eq!(report.verdict, Verdict::Crashed);
    assert_eq!(report.config, fast(3200, 0));
    assert!(boot::parse(&deck.sim.lock().config_txt).is_stock());
}

#[test]
fn a_trial_ends_with_the_next_restart() {
    let mut deck = Deck::new();
    deck.engine.try_boot(fast(2600, 0)).unwrap();
    deck.run(10);
    assert!(deck.trial_runs());
    // A restart of the daemon alone does not end it.
    deck.restart_daemon();
    assert!(deck.trial_runs());
    deck.restart(false);
    assert!(deck.engine.boot_status().trial.is_none());
    assert!(deck.engine.boot_status().running.is_stock());
}

#[test]
fn a_planned_restart_can_be_stopped() {
    let mut deck = Deck::new();
    deck.engine.try_boot(fast(2600, 0)).unwrap();
    assert!(matches!(
        deck.engine.try_boot(fast(2700, 0)),
        Err(Error::Busy(_))
    ));
    deck.run(3);
    deck.engine.cancel_trial().unwrap();
    deck.run(30);
    assert_eq!(deck.starts, 0);
    assert!(deck.sim.lock().tryboot_txt.is_none());
}

#[test]
fn a_test_frees_the_clock_and_notices_errors() {
    let mut deck = Deck::new();
    deck.engine
        .change(Setting::Profile(Profile::Quiet), Source::Ui, None)
        .unwrap();
    deck.engine.start_stress(60).unwrap();
    deck.run(1);
    assert_eq!(deck.sim.lock().limit_khz, 2_400_000);
    deck.run(5);
    let test = deck.engine.boot_status().test;
    assert_eq!(test.verdict, Some(Verdict::Passed));
    assert!(test.rounds > 0 && test.peak_c.is_some());
    assert_eq!(deck.sim.lock().limit_khz, 1_800_000, "the profile is back");

    deck.sim.lock().silicon_mhz = 2350;
    deck.engine.start_stress(600).unwrap();
    deck.run(5);
    let test = deck.engine.boot_status().test;
    assert_eq!(test.verdict, Some(Verdict::Errors));
    assert!(!test.running);
}

#[test]
fn the_search_finds_the_limit_and_waits_for_the_user() {
    let mut deck = Deck::new();
    let original = deck.sim.lock().config_txt.clone();
    deck.engine
        .search_clock(Limits { mhz: 3000, mv: 30 })
        .unwrap();
    deck.run(600);
    let status = deck.engine.boot_status();
    let tuner = status.tuner.unwrap();
    assert_eq!(tuner.stage, Stage::Finished);
    assert_eq!(tuner.best, Some((2900, 30)));
    assert!(
        tuner
            .steps
            .iter()
            .all(|s| s.peak_c.is_some() || s.verdict == Verdict::Crashed)
    );
    // The result runs, but only for this start.
    assert_eq!(status.trial.unwrap().config, fast(2900, 30));
    assert_eq!(deck.sim.lock().config_txt, original);
    let starts = deck.starts;
    deck.run(300);
    assert_eq!(deck.starts, starts, "nothing restarts after the search");

    deck.engine
        .change(Setting::Boot(fast(2900, 30)), Source::Ui, None)
        .unwrap();
    deck.restart(false);
    assert_eq!(deck.engine.boot_status().running, fast(2900, 30));
    assert_eq!(deck.engine.entries(10).unwrap().len(), 1);
}

#[test]
fn the_search_survives_a_restart_of_the_daemon_at_any_time() {
    for pause in [1, 4, 9, 13, 21, 34, 40, 55] {
        let mut deck = Deck::new();
        deck.engine
            .search_clock(Limits { mhz: 2700, mv: 0 })
            .unwrap();
        for _ in 0..80 {
            deck.run(pause + 40);
            deck.restart_daemon();
        }
        let tuner = deck.engine.boot_status().tuner.unwrap();
        assert_eq!(tuner.best, Some((2700, 0)), "pause {pause}");
        assert!(deck.starts <= pideck_core::tuner::MAX_STARTS + 1);
    }
}

#[test]
fn a_stopped_search_stays_stopped() {
    let mut deck = Deck::new();
    deck.engine
        .search_clock(Limits { mhz: 3000, mv: 30 })
        .unwrap();
    deck.run(60);
    deck.engine.cancel_trial().unwrap();
    let starts = deck.starts;
    deck.run(200);
    deck.restart(false);
    deck.run(200);
    assert_eq!(deck.starts, starts + 1);
    let status = deck.engine.boot_status();
    assert!(status.running.is_stock() && status.trial.is_none());
}

#[test]
fn a_broken_card_does_not_lead_to_restarts() {
    let mut deck = Deck::new();
    deck.sim.lock().broken = true;
    assert!(deck.engine.try_boot(fast(2600, 0)).is_err());
    deck.run(20);
    assert_eq!(deck.starts, 0);
}
