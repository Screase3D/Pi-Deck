//! A pretend Raspberry Pi 5. Load, heat and fan influence each other, so the
//! interface and the tests see believable numbers.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::Result;
use crate::board::{
    Board, BootDevice, ClockControl, FanDevice, Reading, Sensors, SlowReading, StressProgress,
    StressRunner,
};
use crate::boot::{self, BootConfig, STOCK_ARM_MHZ};
use crate::host::{Host, HostState, Session};
use crate::power::PmicReading;
use crate::profile::ClockRange;
use crate::services::{FailedUnit, Services, StartTime, SystemFacts, Unit};
use crate::snapshot::{Disk, Machine, Memory, Ssd, Throttle};
use crate::tweak::{Offer, Overview, Tweak, Tweaks};

const MIN_KHZ: u32 = 1_500_000;
const STOCK_KHZ: u32 = 2_400_000;
/// Tests pass faster than on a real board.
const STRESS_SECONDS_PER_TICK: u32 = 30;
/// What a new installation comes with.
const CONFIG_TXT: &str = "# For more options and information see\n\
    # http://rptl.io/configtxt\ndtparam=audio=on\ndtoverlay=vc4-kms-v3d\n\
    max_framebuffers=2\narm_64bit=1\n\n[cm5]\ndtoverlay=dwc2,dr_mode=host\n\n[all]\n";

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
    pub config_txt: String,
    pub tryboot_txt: Option<String>,
    /// Counts the starts.
    pub boot: u32,
    pub trial_boot: bool,
    /// Settings of the current start.
    pub booted: BootConfig,
    /// Highest clock that calculates correctly without more voltage.
    pub silicon_mhz: u16,
    /// Tick and length of the running stress test.
    pub stress: Option<(u64, u32)>,
    /// Ticks since the last start.
    pub since_boot: u64,
    pub failed_unit: bool,
    /// The start waits for the network.
    pub waits_for_network: bool,
    /// Other services that were switched off.
    pub services_off: Vec<String>,
    /// Names of the switches that are on.
    pub tweaks: Vec<Tweak>,
    pub host: HostState,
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
        limit_khz: STOCK_KHZ,
        governor: "ondemand".into(),
        forced_temp: None,
        broken: false,
        config_txt: CONFIG_TXT.into(),
        tryboot_txt: None,
        boot: 1,
        trial_boot: false,
        booted: BootConfig::default(),
        silicon_mhz: 2800,
        stress: None,
        since_boot: 3 * 3600,
        failed_unit: true,
        waits_for_network: true,
        services_off: vec!["fstrim.timer".into()],
        tweaks: vec![Tweak::Watchdog],
        host: HostState {
            hostname: "deck".into(),
            timezone: "Europe/Berlin".into(),
            language: "en_GB.UTF-8".into(),
            keyboard: "gb".into(),
            wifi_country: Some(String::new()),
            ssh: Some(true),
            sessions: [("pideck", "Pi-Deck"), ("plasma", "Plasma (Wayland)")]
                .map(|(id, name)| Session {
                    id: id.into(),
                    name: name.into(),
                })
                .into(),
            session: Some("plasma".into()),
            autologin: true,
            autologin_user: Some("deck".into()),
            login_screen: Some("sddm".into()),
        },
    })));
    (state.board(), state)
}

impl SimHandle {
    /// The same machine for another run of the engine.
    pub fn board(&self) -> Board {
        Board {
            sensors: Box::new(self.clone()),
            fan: Box::new(self.clone()),
            clock: Box::new(self.clone()),
            boot: Box::new(self.clone()),
            stress: Box::new(self.clone()),
            services: Arc::new(self.clone()),
            host: Arc::new(self.clone()),
            tweaks: Arc::new(self.clone()),
            simulated: true,
        }
    }

    /// Goes down and comes up again, like the firmware would do it.
    pub fn restart(&self, trial: bool) {
        let mut s = self.lock();
        s.boot += 1;
        s.since_boot = 0;
        s.stress = None;
        s.released = true;
        s.trial_boot = trial && s.tryboot_txt.is_some();
        let text = match &s.tryboot_txt {
            Some(text) if s.trial_boot => text.clone(),
            _ => s.config_txt.clone(),
        };
        s.booted = boot::parse(&text);
        if s.trial_boot && s.arm_mhz() > s.stable_mhz() + 250 {
            // Does not even get that far. Switched off and on by hand.
            s.boot += 1;
            s.trial_boot = false;
            s.booted = boot::parse(&s.config_txt);
        }
        s.limit_khz = s.max_khz();
    }
}

/// Load between 0 and 1 that wanders like a game would.
fn load(tick: u64) -> f32 {
    let t = tick as f32;
    let wave = (t * 0.21).sin() * 0.12 + (t * 0.057).sin() * 0.2;
    let burst = if tick % 90 < 18 { 0.35 } else { 0.0 };
    (0.34 + wave + burst).clamp(0.05, 1.0)
}

impl SimState {
    fn arm_mhz(&self) -> u16 {
        self.booted.arm_mhz.unwrap_or(STOCK_ARM_MHZ)
    }

    fn stable_mhz(&self) -> u16 {
        self.silicon_mhz + u16::from(self.booted.voltage_mv) * 4
    }

    fn max_khz(&self) -> u32 {
        u32::from(self.arm_mhz()) * 1000
    }

    fn load(&self) -> f32 {
        if self.stress.is_some() {
            1.0
        } else {
            load(self.tick)
        }
    }

    fn cpu_watts(&self) -> f32 {
        let clock = self.limit_khz as f32 / STOCK_KHZ as f32;
        0.6 + self.load() * 5.2 * clock * clock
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
            page_size: if self.lock().booted.small_pages {
                4096
            } else {
                16384
            },
            has_fan: true,
            has_clock_control: true,
            has_power_sensor: true,
            has_ssd: true,
        }
    }

    fn read(&mut self) -> Reading {
        let mut s = self.lock();
        s.tick += 1;
        s.since_boot += 1;
        let load_now = s.load();
        let target = 35.0 + s.cpu_watts() * 8.2 - f32::from(s.fan) * 0.18;
        let speed = if s.stress.is_some() { 0.45 } else { 0.08 };
        s.temp += (target - s.temp) * speed;
        let cores = [1.25, 0.8, 1.05, 0.9].map(|f: f32| (load_now * f * 100.0).min(100.0));
        Reading {
            uptime_s: s.since_boot,
            cpu_usage: cores.iter().sum::<f32>() / 4.0,
            core_usage: cores.to_vec(),
            cpu_khz: Some(if load_now > 0.3 { s.limit_khz } else { MIN_KHZ }),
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
                ram_w: 0.3 + s.load() * 0.4,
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
                pcie_gen: Some(if s.booted.pcie_gen3 { 3 } else { 2 }),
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
        Some(ClockRange {
            min_khz: MIN_KHZ,
            max_khz: self.lock().max_khz(),
        })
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

impl BootDevice for SimHandle {
    fn available(&self) -> bool {
        true
    }

    fn config(&self) -> Result<String> {
        Ok(self.lock().config_txt.clone())
    }

    fn save_config(&mut self, text: &str) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.config_txt = text.into();
        Ok(())
    }

    fn save_trial(&mut self, text: &str) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.tryboot_txt = Some(text.into());
        Ok(())
    }

    fn remove_trial(&mut self) -> Result<()> {
        self.lock().tryboot_txt = None;
        Ok(())
    }

    fn is_trial(&self) -> bool {
        self.lock().trial_boot
    }

    fn boot_id(&self) -> String {
        format!("start-{}", self.lock().boot)
    }

    fn settle_seconds(&self) -> u32 {
        3
    }

    fn has_small_pages(&self) -> bool {
        true
    }
}

impl StressRunner for SimHandle {
    fn start(&mut self, seconds: u32, _config: &BootConfig) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.stress = Some((s.tick, seconds));
        Ok(())
    }

    fn progress(&mut self) -> StressProgress {
        let mut s = self.lock();
        let Some((begun, seconds)) = s.stress else {
            return StressProgress::default();
        };
        let ticks = (s.tick - begun) as u32;
        let elapsed = ticks * STRESS_SECONDS_PER_TICK;
        // Only counts if the profile lets the clock go that high.
        let mhz = (s.limit_khz / 1000).min(u32::from(s.arm_mhz())) as u16;
        let ended = (elapsed >= seconds).then_some(true);
        if ended.is_some() {
            s.stress = None;
        }
        StressProgress {
            elapsed,
            rounds: u64::from(elapsed) * 52,
            errors: u64::from(ticks >= 2 && mhz > s.stable_mhz()),
            ended,
            crashed: ticks >= 2 && mhz > s.stable_mhz() + 80,
        }
    }

    fn stop(&mut self) {
        self.lock().stress = None;
    }
}

const SIM_WAITING: &str = "NetworkManager-wait-online.service";
const SIM_WAITING_TOO: &str = "systemd-networkd-wait-online.service";

/// Name, description, seconds at the start and megabytes.
const SIM_UNITS: &[(&str, &str, f32, u64)] = &[
    (SIM_WAITING, "Network Manager Wait Online", 22.0, 0),
    (SIM_WAITING_TOO, "Wait for Network to be Configured", 0.0, 0),
    ("ModemManager.service", "Modem Manager", 1.2, 6),
    ("apt-daily.timer", "Daily apt download activities", 0.0, 0),
    ("avahi-daemon.service", "Avahi mDNS/DNS-SD Stack", 0.2, 2),
    ("cups.service", "CUPS Scheduler", 0.4, 9),
    (
        "docker.service",
        "Docker Application Container Engine",
        3.4,
        74,
    ),
    (
        "fstrim.timer",
        "Discard unused filesystem blocks once a week",
        0.0,
        0,
    ),
    (
        "nginx.service",
        "A high performance web server and a reverse proxy server",
        0.3,
        11,
    ),
];

impl Services for SimHandle {
    fn facts(&self) -> SystemFacts {
        let waits = |unit| self.enabled(unit) == Some(true);
        let (first, second) = (waits(SIM_WAITING), waits(SIM_WAITING_TOO));
        SystemFacts {
            failed: self.failed(),
            optional: vec![
                StartTime {
                    unit: SIM_WAITING.into(),
                    seconds: 22.0,
                    enabled: first,
                },
                StartTime {
                    unit: SIM_WAITING_TOO.into(),
                    seconds: 0.0,
                    enabled: second,
                },
            ],
            startup_s: Some(41.0),
            kernel: Vec::new(),
            clock_synced: Some(true),
            clock_asks: Some(true),
            cuts_power: None,
            missing: Vec::new(),
            disorder: Vec::new(),
            conflicts: Vec::new(),
        }
    }

    fn failed(&self) -> Vec<FailedUnit> {
        let failed = self.lock().failed_unit.then(|| FailedUnit {
            name: "nas-mount.service".into(),
            description: "Mount the NAS".into(),
        });
        failed.into_iter().collect()
    }

    fn enabled(&self, unit: &str) -> Option<bool> {
        let s = self.lock();
        if unit == SIM_WAITING {
            return Some(s.waits_for_network);
        }
        SIM_UNITS
            .iter()
            .any(|(name, ..)| *name == unit)
            .then(|| !s.services_off.iter().any(|name| name == unit))
    }

    fn set_enabled(&self, unit: &str, enabled: bool) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        if unit == SIM_WAITING {
            s.waits_for_network = enabled;
            return Ok(());
        }
        s.services_off.retain(|name| name != unit);
        if !enabled {
            s.services_off.push(unit.into());
        }
        Ok(())
    }

    fn units(&self, _also: &[String]) -> Vec<Unit> {
        let s = self.lock();
        SIM_UNITS
            .iter()
            .map(|&(unit, about, seconds, megabytes)| {
                let enabled = match unit {
                    SIM_WAITING => s.waits_for_network,
                    _ => !s.services_off.iter().any(|name| name == unit),
                };
                Unit {
                    unit: unit.into(),
                    about: about.into(),
                    enabled,
                    active: enabled && megabytes > 0,
                    seconds,
                    memory: if enabled { megabytes * 1024 * 1024 } else { 0 },
                    useful: unit == "fstrim.timer",
                }
            })
            .collect()
    }

    fn restart(&self, _unit: &str) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.failed_unit = false;
        Ok(())
    }
}

impl Tweaks for SimHandle {
    fn state(&self, id: Tweak) -> Offer {
        Offer {
            id,
            on: self.lock().tweaks.contains(&id),
            possible: true,
            busy: false,
        }
    }

    fn set(&self, id: Tweak, on: bool) -> Result<()> {
        let mut s = self.lock();
        s.check()?;
        s.tweaks.retain(|t| *t != id);
        if on {
            s.tweaks.push(id);
        }
        Ok(())
    }

    fn overview(&self) -> Overview {
        Overview {
            tweaks: Tweak::ALL.map(|t| Tweaks::state(self, t)).to_vec(),
            services: self.facts().optional,
            bootloader: self.bootloader(),
        }
    }

    fn closed(&self) -> Vec<String> {
        Vec::new()
    }

    fn bootloader(&self) -> BTreeMap<String, String> {
        [
            ("POWER_OFF_ON_HALT", "0"),
            ("BOOT_ORDER", "0xf416"),
            ("version", "2026/05/08 15:13:17"),
        ]
        .map(|(k, v)| (k.into(), v.into()))
        .into()
    }
}

impl Host for SimHandle {
    fn state(&self) -> HostState {
        self.lock().host.clone()
    }

    fn timezones(&self) -> Vec<String> {
        ["Europe/Berlin", "Europe/Vienna", "Europe/Zurich", "Etc/UTC"]
            .map(String::from)
            .into()
    }

    fn set_hostname(&self, name: &str) -> Result<()> {
        self.lock().check()?;
        self.lock().host.hostname = name.into();
        Ok(())
    }

    fn set_timezone(&self, zone: &str) -> Result<()> {
        self.lock().check()?;
        self.lock().host.timezone = zone.into();
        Ok(())
    }

    fn languages(&self) -> Vec<String> {
        ["de_AT", "de_CH", "de_DE", "en_GB", "en_US", "fr_FR"]
            .map(|name| format!("{name}.UTF-8"))
            .into()
    }

    fn set_language(&self, name: &str) -> Result<()> {
        self.lock().check()?;
        self.lock().host.language = name.into();
        Ok(())
    }

    fn set_keyboard(&self, name: &str) -> Result<()> {
        self.lock().check()?;
        self.lock().host.keyboard = name.into();
        Ok(())
    }

    fn set_wifi_country(&self, code: &str) -> Result<()> {
        self.lock().check()?;
        self.lock().host.wifi_country = Some(code.into());
        Ok(())
    }

    fn set_ssh(&self, on: bool) -> Result<()> {
        self.lock().check()?;
        self.lock().host.ssh = Some(on);
        Ok(())
    }

    fn set_session(&self, id: &str) -> Result<()> {
        self.lock().check()?;
        self.lock().host.session = Some(id.into());
        Ok(())
    }

    fn set_autologin(&self, user: &str) -> Result<()> {
        self.lock().check()?;
        let host = &mut self.lock().host;
        host.autologin = !user.is_empty();
        host.autologin_user = host.autologin.then(|| user.to_owned());
        Ok(())
    }
}
