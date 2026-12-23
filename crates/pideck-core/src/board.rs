//! The seam between the rules and the hardware. `pi` implements it for a
//! Raspberry Pi 5, `sim` for every other machine and for tests.

use crate::Result;
use crate::profile::ClockRange;
use crate::snapshot::{Disk, Machine, Memory, Ssd, Throttle};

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

pub struct Board {
    pub sensors: Box<dyn Sensors>,
    pub fan: Box<dyn FanDevice>,
    pub clock: Box<dyn ClockControl>,
    pub simulated: bool,
}
