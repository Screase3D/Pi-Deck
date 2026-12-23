//! The seam between the rules and the hardware. `pi` implements it for a
//! Raspberry Pi 5, `sim` for every other machine and for tests.

use std::sync::Arc;

use crate::Result;
use crate::boot::BootConfig;
use crate::host::Host;
use crate::profile::ClockRange;
use crate::services::Services;
use crate::snapshot::{Disk, Machine, Memory, Ssd, Throttle};
use crate::tweak::Tweaks;

/// Raw readings of one moment.
#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub uptime_s: u64,
    pub cpu_usage: f32,
    pub core_usage: Vec<f32>,
    pub cpu_khz: Option<u32>,
    pub gpu_usage: Option<f32>,
    pub temp_c: Option<f32>,
    pub memory: Memory,
}

/// Readings that cost more, because they start a helper program.
#[derive(Clone, Debug, Default)]
pub struct SlowReading {
    pub pmic: Option<crate::power::PmicReading>,
    pub throttle: Option<Throttle>,
    pub disk: Option<Disk>,
    pub ssd: Option<Ssd>,
}

pub trait Sensors: Send {
    fn machine(&self) -> Machine;
    fn read(&mut self) -> Reading;
    fn read_slow(&mut self) -> SlowReading;
}

pub trait FanDevice: Send {
    fn present(&self) -> bool;
    /// Speed in percent as the hardware reports it.
    fn speed(&self) -> Option<u8>;
    fn rpm(&self) -> Option<u32>;
    fn set_speed(&mut self, percent: u8) -> Result<()>;
    /// Hands the fan back to the kernel.
    fn release(&mut self, temp_c: Option<f32>) -> Result<()>;
}

pub trait ClockControl: Send {
    fn range(&self) -> Option<ClockRange>;
    fn limit_khz(&self) -> Option<u32>;
    fn set_limit_khz(&mut self, khz: u32) -> Result<()>;
    fn governors(&self) -> Vec<String>;
    fn set_governor(&mut self, name: &str) -> Result<()>;
}

/// The files the firmware reads and the flag it sets.
pub trait BootDevice: Send {
    /// There is a `config.txt` that can be changed.
    fn available(&self) -> bool;
    fn config(&self) -> Result<String>;
    /// Replaces `config.txt` in a way that survives a power cut.
    fn save_config(&mut self, text: &str) -> Result<()>;
    fn save_trial(&mut self, text: &str) -> Result<()>;
    fn remove_trial(&mut self) -> Result<()>;
    /// This start used `tryboot.txt`.
    fn is_trial(&self) -> bool;
    /// Different after every start.
    fn boot_id(&self) -> String;
    /// Seconds a start needs until the desktop is up and the load is normal.
    fn settle_seconds(&self) -> u32 {
        25
    }
    /// The kernel with small pages is installed.
    fn has_small_pages(&self) -> bool;
}

/// Progress of the stress test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StressProgress {
    /// Seconds since the start.
    pub elapsed: u32,
    pub rounds: u64,
    pub errors: u64,
    /// `Some(false)` if the test itself died, which counts as an error.
    pub ended: Option<bool>,
    /// The machine went down. Only the simulation can tell.
    pub crashed: bool,
}

pub trait StressRunner: Send {
    /// `config` only matters for the simulation.
    fn start(&mut self, seconds: u32, config: &BootConfig) -> Result<()>;
    fn progress(&mut self) -> StressProgress;
    fn stop(&mut self);
}

pub struct Board {
    pub sensors: Box<dyn Sensors>,
    pub fan: Box<dyn FanDevice>,
    pub clock: Box<dyn ClockControl>,
    pub boot: Box<dyn BootDevice>,
    pub stress: Box<dyn StressRunner>,
    /// Shared, because collecting the facts takes too long for the engine.
    pub services: Arc<dyn Services>,
    pub host: Arc<dyn Host>,
    pub tweaks: Arc<dyn Tweaks>,
    pub simulated: bool,
}
