//! A pretend Raspberry Pi 5. Load, heat and fan influence each other, so the
//! interface and the tests see believable numbers.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::Result;
use crate::board::{Board, ClockControl, FanDevice, Reading, Sensors, SlowReading};
use crate::power::PmicReading;
use crate::profile::ClockRange;
use crate::snapshot::{Disk, Machine, Memory, Ssd, Throttle};

const RANGE: ClockRange = ClockRange {
    min_khz: 1_500_000,
    max_khz: 2_400_000,
};

#[derive(Debug)]
pub struct SimState {
    pub tick: u64,
    pub temp: f32,
    pub fan: u8,
    /// `true` while the kernel is in charge of the fan.
    pub released: bool,
    pub limit_khz: u32,
    pub governor: String,
    /// Fixed temperature for tests. `Some(None)` is a broken sensor.
    pub forced_temp: Option<Option<f32>>,
    /// Makes the next writes fail, for tests.
    pub broken: bool,
}

/// Handle to look into the simulation and to change it.
#[derive(Clone, Debug)]
pub struct SimHandle(Arc<Mutex<SimState>>);

impl SimHandle {
    pub fn lock(&self) -> MutexGuard<'_, SimState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn board() -> (Board, SimHandle) {
    let state = SimHandle(Arc::new(Mutex::new(SimState {
        tick: 0,
        temp: 48.0,
        fan: 0,
        released: true,
        limit_khz: RANGE.max_khz,
        governor: "ondemand".into(),
        forced_temp: None,
        broken: false,
    })));
    let board = Board {
        sensors: Box::new(state.clone()),
        fan: Box::new(state.clone()),
        clock: Box::new(state.clone()),
        simulated: true,
    };
    (board, state)
}

/// Load between 0 and 1 that wanders like a game would.
fn load(tick: u64) -> f32 {
    let t = tick as f32;
    let wave = (t * 0.21).sin() * 0.12 + (t * 0.057).sin() * 0.2;
    let burst = if tick % 90 < 18 { 0.35 } else { 0.0 };
    (0.34 + wave + burst).clamp(0.05, 1.0)
}

impl SimState {
    fn cpu_watts(&self) -> f32 {
        let clock = self.limit_khz as f32 / RANGE.max_khz as f32;
        0.6 + load(self.tick) * 5.2 * clock * clock
    }

    fn check(&self) -> Result<()> {
        if self.broken {
            return Err(crate::Error::Failed("simulated hardware fault".into()));
        }
        Ok(())
    }
}

impl Sensors for SimHandle {
    fn machine(&self) -> Machine {
        Machine {
            model: "Raspberry Pi 5 Model B (Simulation)".into(),
            kernel: "6.18.0-sim-2712".into(),
            page_size: 16384,
            has_fan: true,
            has_clock_control: true,
            has_power_sensor: true,
            has_ssd: true,
        }
    }

    fn read(&mut self) -> Reading {
        let mut s = self.lock();
        s.tick += 1;
        let load_now = load(s.tick);
        let target = 34.0 + s.cpu_watts() * 11.0 - f32::from(s.fan) * 0.16;
        s.temp += (target - s.temp) * 0.08;
        let cores = [1.25, 0.8, 1.05, 0.9].map(|f: f32| (load_now * f * 100.0).min(100.0));
        Reading {
            uptime_s: 3 * 3600 + s.tick,
            cpu_usage: cores.iter().sum::<f32>() / 4.0,
            core_usage: cores.to_vec(),
            cpu_khz: Some(if load_now > 0.3 {
                s.limit_khz
            } else {
                RANGE.min_khz
            }),
            gpu_usage: Some((load_now * 70.0).min(100.0)),
            temp_c: s.forced_temp.unwrap_or(Some(s.temp)),
            memory: Memory {
                total_mb: 8064,
                used_mb: 2300 + (load_now * 900.0) as u32,
            },
        }
    }

    fn read_slow(&mut self) -> SlowReading {
        let s = self.lock();
        let cpu_w = s.cpu_watts();
        SlowReading {
            pmic: Some(PmicReading {
                input_v: Some(5.13 - cpu_w * 0.012),
                cpu_w,
                ram_w: 0.3 + load(s.tick) * 0.4,
                other_w: 0.9,
            }),
            throttle: Some(Throttle::default()),
            disk: Some(Disk {
                total_gb: 235.0,
                free_gb: 163.0,
            }),
            ssd: Some(Ssd {
                model: "Simulated NVMe".into(),
                temp_c: Some(41.0),
                pcie_gen: Some(3),
            }),
        }
    }
}

impl FanDevice for SimHandle {
    fn present(&self) -> bool {
        true
    }

    fn speed(&self) -> Option<u8> {
        Some(self.lock().fan)
    }

    fn rpm(&self) -> Option<u32> {
        None
    }

    fn set_speed(&mut self, percent: u8) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.fan = percent.min(100);
        s.released = false;
        Ok(())
    }

    fn release(&mut self, _temp_c: Option<f32>) -> Result<()> {
        self.lock().released = true;
        Ok(())
    }
}

impl ClockControl for SimHandle {
    fn range(&self) -> Option<ClockRange> {
        Some(RANGE)
    }

    fn limit_khz(&self) -> Option<u32> {
        Some(self.lock().limit_khz)
    }

    fn set_limit_khz(&mut self, khz: u32) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.limit_khz = khz;
        Ok(())
    }

    fn governors(&self) -> Vec<String> {
        ["ondemand", "performance", "schedutil"]
            .map(String::from)
            .to_vec()
    }

    fn set_governor(&mut self, name: &str) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.governor = name.into();
        Ok(())
    }
}
