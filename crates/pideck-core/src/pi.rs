//! Raspberry Pi 5 hardware through sysfs, procfs and `vcgencmd`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::board::{Board, ClockControl, FanDevice, Reading, Sensors, SlowReading};
use crate::pi_boot::{FirmwareFiles, StressProcess};
use crate::power::parse_pmic;
use crate::profile::ClockRange;
use crate::snapshot::{Disk, Machine, Memory, Ssd, Throttle};
use crate::{Error, Result};

const CPUFREQ: &str = "sys/devices/system/cpu/cpufreq/policy0";

/// Root of the file system the readings come from. Tests point it at a copy.
#[derive(Clone, Debug)]
struct Root(PathBuf);

impl Root {
    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }

    fn text(&self, relative: &str) -> Option<String> {
        read_text(&self.path(relative))
    }

    fn number<T: std::str::FromStr>(&self, relative: &str) -> Option<T> {
        self.text(relative)?.parse().ok()
    }

    /// Entries of a directory in a stable order.
    fn entries(&self, relative: &str) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(self.path(relative))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        found.sort();
        found
    }
}

fn read_text(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    Some(text.trim_matches(['\0', '\n', ' ']).to_owned())
}

fn read_number<T: std::str::FromStr>(path: &Path) -> Option<T> {
    read_text(path)?.parse().ok()
}

fn write_text(path: &Path, value: &str) -> Result<()> {
    fs::write(path, value).map_err(|e| Error::io(path, e))
}

/// Runs the firmware tool. Separate so that tests can answer for it.
pub trait Firmware: Send {
    fn query(&self, args: &[&str]) -> Option<String>;
}

pub struct Vcgencmd;

impl Firmware for Vcgencmd {
    fn query(&self, args: &[&str]) -> Option<String> {
        const TIMEOUT: Duration = Duration::from_secs(2);
        let mut child = Command::new("vcgencmd")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let deadline = Instant::now() + TIMEOUT;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        };
        let mut text = String::new();
        child.stdout.take()?.read_to_string(&mut text).ok()?;
        status.success().then_some(text)
    }
}

pub fn board() -> Board {
    board_at(PathBuf::from("/"), Box::new(Vcgencmd))
}

fn board_at(root: PathBuf, firmware: Box<dyn Firmware>) -> Board {
    let root = Root(root);
    Board {
        services: std::sync::Arc::new(crate::services::Systemd),
        host: std::sync::Arc::new(crate::host::Linux::default()),
        tweaks: std::sync::Arc::new(crate::tweak::System::default()),
        boot: Box::new(FirmwareFiles::find(&root.0)),
        stress: Box::new(StressProcess::default()),
        fan: Box::new(PwmFan::find(&root)),
        clock: Box::new(CpuFreq { root: root.clone() }),
        sensors: Box::new(PiSensors::new(root, firmware)),
        simulated: false,
    }
}

/// Model name from the device tree, empty on other machines.
pub fn model() -> String {
    read_text(Path::new("/proc/device-tree/model")).unwrap_or_default()
}

// ---------------------------------------------------------------- sensors

struct PiSensors {
    root: Root,
    firmware: Box<dyn Firmware>,
    gpu_stats: Option<PathBuf>,
    last_cpu: Vec<CpuTimes>,
    last_gpu: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct CpuTimes {
    busy: u64,
    total: u64,
}

impl CpuTimes {
    fn usage_since(self, before: Self) -> f32 {
        let total = self.total.saturating_sub(before.total);
        if total == 0 {
            return 0.0;
        }
        let busy = self.busy.saturating_sub(before.busy);
        (busy as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
    }
}

/// First entry is the sum of all cores, the others are the cores.
fn parse_stat(text: &str) -> Vec<CpuTimes> {
    text.lines()
        .take_while(|l| l.starts_with("cpu"))
        .map(|line| {
            let fields: Vec<u64> = line
                .split_whitespace()
                .skip(1)
                .take(8)
                .filter_map(|f| f.parse().ok())
                .collect();
            let total: u64 = fields.iter().sum();
            // idle and iowait
            let idle: u64 = fields.iter().skip(3).take(2).sum();
            CpuTimes {
                busy: total - idle,
                total,
            }
        })
        .collect()
}

fn parse_meminfo(text: &str) -> Memory {
    let kb = |key: &str| -> u64 {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
            .and_then(|v| v.split_whitespace().next()?.parse().ok())
            .unwrap_or(0)
    };
    let total = kb("MemTotal");
    Memory {
        total_mb: (total / 1024) as u32,
        used_mb: (total.saturating_sub(kb("MemAvailable")) / 1024) as u32,
    }
}

/// Timestamp and busy time in nanoseconds of the render queue.
fn parse_gpu_stats(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("render"))?;
    let mut fields = line.split_whitespace().skip(1);
    let timestamp = fields.next()?.parse().ok()?;
    let busy = fields.nth(1)?.parse().ok()?;
    Some((timestamp, busy))
}

fn pcie_generation(link_speed: &str) -> Option<u8> {
    match link_speed.split_whitespace().next()? {
        "2.5" => Some(1),
        "5.0" | "5" => Some(2),
        "8.0" | "8" => Some(3),
        "16.0" | "16" => Some(4),
        _ => None,
    }
}

impl PiSensors {
    fn new(root: Root, firmware: Box<dyn Firmware>) -> Self {
        let gpu_stats = root
            .entries("sys/bus/platform/devices")
            .into_iter()
            .filter(|p| p.to_string_lossy().ends_with(".v3d"))
            .map(|p| p.join("gpu_stats"))
            .find(|p| p.exists());
        Self {
            root,
            firmware,
            gpu_stats,
            last_cpu: Vec::new(),
            last_gpu: None,
        }
    }

    fn gpu_usage(&mut self) -> Option<f32> {
        let now = parse_gpu_stats(&fs::read_to_string(self.gpu_stats.as_ref()?).ok()?)?;
        let before = self.last_gpu.replace(now)?;
        let elapsed = now.0.checked_sub(before.0).filter(|e| *e > 0)?;
        let busy = now.1.saturating_sub(before.1);
        Some((busy as f32 / elapsed as f32 * 100.0).clamp(0.0, 100.0))
    }

    fn throttle(&self) -> Option<Throttle> {
        let text = self.firmware.query(&["get_throttled"])?;
        let hex = text.trim().strip_prefix("throttled=0x")?;
        u32::from_str_radix(hex, 16).ok().map(Throttle::from_bits)
    }

    fn disk(&self) -> Option<Disk> {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        let stat = rustix::fs::statvfs(&self.root.0).ok()?;
        let block = stat.f_frsize as f64;
        Some(Disk {
            total_gb: (stat.f_blocks as f64 * block / GB) as f32,
            free_gb: (stat.f_bavail as f64 * block / GB) as f32,
        })
    }

    fn ssd(&self) -> Option<Ssd> {
        let base = self.root.entries("sys/class/nvme").into_iter().next()?;
        let temp = fs::read_dir(&base)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("hwmon"))
            })
            .and_then(|p| {
                // Older kernels put the sensor one level deeper.
                read_number::<f32>(&p.join("temp1_input")).or_else(|| {
                    let inner = fs::read_dir(&p).ok()?.flatten().next()?.path();
                    read_number(&inner.join("temp1_input"))
                })
            });
        Some(Ssd {
            model: read_text(&base.join("model")).unwrap_or_default(),
            temp_c: temp.map(|t| t / 1000.0),
            pcie_gen: read_text(&base.join("device/current_link_speed"))
                .and_then(|s| pcie_generation(&s)),
        })
    }
}

impl Sensors for PiSensors {
    fn machine(&self) -> Machine {
        Machine {
            model: self.root.text("proc/device-tree/model").unwrap_or_default(),
            kernel: self
                .root
                .text("proc/sys/kernel/osrelease")
                .unwrap_or_default(),
            page_size: rustix::param::page_size() as u32,
            has_fan: PwmFan::find(&self.root).present(),
            has_clock_control: self.root.path(CPUFREQ).exists(),
            has_power_sensor: self
                .firmware
                .query(&["pmic_read_adc"])
                .and_then(|t| parse_pmic(&t))
                .is_some(),
            has_ssd: !self.root.entries("sys/class/nvme").is_empty(),
        }
    }

    fn read(&mut self) -> Reading {
        let now = parse_stat(&self.root.text("proc/stat").unwrap_or_default());
        let mut usage: Vec<f32> = now
            .iter()
            .enumerate()
            .map(|(i, t)| {
                self.last_cpu
                    .get(i)
                    .map_or(0.0, |before| t.usage_since(*before))
            })
            .collect();
        self.last_cpu = now;
        let total = if usage.is_empty() {
            0.0
        } else {
            usage.remove(0)
        };
        Reading {
            uptime_s: self
                .root
                .text("proc/uptime")
                .and_then(|t| t.split('.').next()?.parse().ok())
                .unwrap_or(0),
            cpu_usage: total,
            core_usage: usage,
            cpu_khz: self.root.number(&format!("{CPUFREQ}/scaling_cur_freq")),
            gpu_usage: self.gpu_usage(),
            temp_c: self
                .root
                .number::<f32>("sys/class/thermal/thermal_zone0/temp")
                .map(|t| t / 1000.0),
            memory: parse_meminfo(&self.root.text("proc/meminfo").unwrap_or_default()),
        }
    }

    fn read_slow(&mut self) -> SlowReading {
        SlowReading {
            pmic: self
                .firmware
                .query(&["pmic_read_adc"])
                .and_then(|t| parse_pmic(&t)),
            throttle: self.throttle(),
            disk: self.disk(),
            ssd: self.ssd(),
        }
    }
}

// -------------------------------------------------------------------- fan

/// The fan connector of the Raspberry Pi 5, driven by the kernel module
/// `pwm-fan`. The thermal governor of the kernel keeps running, so the engine
/// checks the speed on every step and corrects it.
struct PwmFan {
    hwmon: Option<PathBuf>,
    cooling: Option<PathBuf>,
    zone: PathBuf,
}

impl PwmFan {
    fn find(root: &Root) -> Self {
        let hwmon = root.entries("sys/class/hwmon").into_iter().find(|p| {
            read_text(&p.join("name")).as_deref() == Some("pwmfan") && p.join("pwm1").exists()
        });
        let cooling = root
            .entries("sys/class/thermal")
            .into_iter()
            .filter(|p| p.to_string_lossy().contains("cooling_device"))
            .find(|p| read_text(&p.join("type")).as_deref() == Some("pwm-fan"));
        Self {
            hwmon,
            cooling,
            zone: root.path("sys/class/thermal/thermal_zone0"),
        }
    }

    /// Step the kernel would choose, taken from its own trip points.
    fn kernel_state(&self, temp_c: Option<f32>, max: u32) -> u32 {
        let Some(temp) = temp_c else { return max };
        let reached = (0..12)
            .filter(|n| {
                read_text(&self.zone.join(format!("trip_point_{n}_type"))).as_deref()
                    == Some("active")
            })
            .filter_map(|n| read_number::<f32>(&self.zone.join(format!("trip_point_{n}_temp"))))
            .filter(|trip| temp >= trip / 1000.0)
            .count();
        (reached as u32).min(max)
    }
}

impl FanDevice for PwmFan {
    fn present(&self) -> bool {
        self.hwmon.is_some()
    }

    fn speed(&self) -> Option<u8> {
        let pwm: f32 = read_number(&self.hwmon.as_ref()?.join("pwm1"))?;
        Some((pwm / 255.0 * 100.0).round() as u8)
    }

    fn rpm(&self) -> Option<u32> {
        let rpm = read_number(&self.hwmon.as_ref()?.join("fan1_input"))?;
        // Zero while the fan is driven means there is no tachometer wire.
        (rpm > 0 || self.speed() == Some(0)).then_some(rpm)
    }

    fn set_speed(&mut self, percent: u8) -> Result<()> {
        let hwmon = self
            .hwmon
            .as_ref()
            .ok_or_else(|| Error::Unsupported("no controllable fan found".into()))?;
        let pwm = (f32::from(percent.min(100)) / 100.0 * 255.0).round() as u8;
        write_text(&hwmon.join("pwm1"), &pwm.to_string())
    }

    fn release(&mut self, temp_c: Option<f32>) -> Result<()> {
        let Some(cooling) = &self.cooling else {
            // Without a governor nobody would take over, so stay safe.
            return if self.present() {
                self.set_speed(100)
            } else {
                Ok(())
            };
        };
        let state_file = cooling.join("cur_state");
        let max: u32 = read_number(&cooling.join("max_state")).unwrap_or(4);
        let state = self.kernel_state(temp_c, max);
        // The driver ignores a step it believes to be active already.
        write_text(&state_file, &max.to_string())?;
        write_text(&state_file, &state.to_string())
    }
}

/// Used after the daemon has died, see `ExecStopPost` in its unit.
pub fn release_fan() -> Result<()> {
    let root = Root(PathBuf::from("/"));
    let temp = root
        .number::<f32>("sys/class/thermal/thermal_zone0/temp")
        .map(|t| t / 1000.0);
    PwmFan::find(&root).release(temp)
}

// ------------------------------------------------------------------ clock

struct CpuFreq {
    root: Root,
}

impl ClockControl for CpuFreq {
    fn range(&self) -> Option<ClockRange> {
        Some(ClockRange {
            min_khz: self.root.number(&format!("{CPUFREQ}/cpuinfo_min_freq"))?,
            max_khz: self.root.number(&format!("{CPUFREQ}/cpuinfo_max_freq"))?,
        })
    }

    fn limit_khz(&self) -> Option<u32> {
        self.root.number(&format!("{CPUFREQ}/scaling_max_freq"))
    }

    fn set_limit_khz(&mut self, khz: u32) -> Result<()> {
        write_text(
            &self.root.path(&format!("{CPUFREQ}/scaling_max_freq")),
            &khz.to_string(),
        )
    }

    fn governors(&self) -> Vec<String> {
        self.root
            .text(&format!("{CPUFREQ}/scaling_available_governors"))
            .map(|t| t.split_whitespace().map(String::from).collect())
            .unwrap_or_default()
    }

    fn set_governor(&mut self, name: &str) -> Result<()> {
        write_text(
            &self.root.path(&format!("{CPUFREQ}/scaling_governor")),
            name,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeFirmware;
    impl Firmware for FakeFirmware {
        fn query(&self, args: &[&str]) -> Option<String> {
            match args {
                ["get_throttled"] => Some("throttled=0x50000\n".into()),
                ["pmic_read_adc"] => Some(
                    "VDD_CORE_A current(7)=2.0A\nVDD_CORE_V volt(15)=0.9V\nEXT5V_V volt(24)=5.1V\n"
                        .into(),
                ),
                _ => None,
            }
        }
    }

    fn put(root: &Path, file: &str, text: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// The files of a Raspberry Pi 5 that matter here.
    fn fake_pi() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        put(
            r,
            "proc/device-tree/model",
            "Raspberry Pi 5 Model B Rev 1.0\0",
        );
        put(r, "proc/sys/kernel/osrelease", "6.12.47+rpt-rpi-2712\n");
        put(r, "proc/uptime", "4242.17 9000.00\n");
        put(
            r,
            "proc/meminfo",
            "MemTotal:        8257536 kB\nMemFree: 1 kB\nMemAvailable:    6160384 kB\n",
        );
        put(
            r,
            "proc/stat",
            "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 100 0 100 800 0 0 0 0 0 0\nintr 1\n",
        );
        put(r, "sys/class/thermal/thermal_zone0/temp", "57100\n");
        for (n, (kind, temp)) in [
            ("critical", 110_000),
            ("active", 50_000),
            ("active", 60_000),
            ("active", 67_500),
            ("active", 75_000),
        ]
        .iter()
        .enumerate()
        {
            put(
                r,
                &format!("sys/class/thermal/thermal_zone0/trip_point_{n}_type"),
                kind,
            );
            put(
                r,
                &format!("sys/class/thermal/thermal_zone0/trip_point_{n}_temp"),
                &temp.to_string(),
            );
        }
        put(r, "sys/class/thermal/cooling_device0/type", "pwm-fan\n");
        put(r, "sys/class/thermal/cooling_device0/max_state", "4\n");
        put(r, "sys/class/thermal/cooling_device0/cur_state", "1\n");
        put(r, "sys/class/hwmon/hwmon0/name", "cpu_thermal\n");
        put(r, "sys/class/hwmon/hwmon2/name", "pwmfan\n");
        put(r, "sys/class/hwmon/hwmon2/pwm1", "75\n");
        put(r, "sys/class/hwmon/hwmon2/fan1_input", "0\n");
        put(r, "sys/class/nvme/nvme0/model", "Test SSD 256GB   \n");
        put(r, "sys/class/nvme/nvme0/hwmon1/temp1_input", "41850\n");
        put(
            r,
            "sys/class/nvme/nvme0/device/current_link_speed",
            "8.0 GT/s PCIe\n",
        );
        put(
            r,
            "sys/bus/platform/devices/1002000000.v3d/gpu_stats",
            "queue\ttimestamp\tjobs\truntime\nbin\t1000\t1\t10\nrender\t1000\t5\t100\n",
        );
        let f = CPUFREQ;
        put(r, &format!("{f}/cpuinfo_min_freq"), "1500000\n");
        put(r, &format!("{f}/cpuinfo_max_freq"), "2400000\n");
        put(r, &format!("{f}/scaling_cur_freq"), "1800000\n");
        put(r, &format!("{f}/scaling_max_freq"), "2400000\n");
        put(r, &format!("{f}/scaling_governor"), "ondemand\n");
        put(
            r,
            &format!("{f}/scaling_available_governors"),
            "conservative ondemand userspace powersave performance schedutil\n",
        );
        dir
    }

    fn open(dir: &tempfile::TempDir) -> Board {
        board_at(dir.path().to_owned(), Box::new(FakeFirmware))
    }

    #[test]
    fn describes_the_machine() {
        let dir = fake_pi();
        let m = open(&dir).sensors.machine();
        assert_eq!(m.model, "Raspberry Pi 5 Model B Rev 1.0");
        assert_eq!(m.kernel, "6.12.47+rpt-rpi-2712");
        assert!(m.has_fan && m.has_clock_control && m.has_power_sensor && m.has_ssd);
    }

    #[test]
    fn reads_the_fast_values() {
        let dir = fake_pi();
        let mut board = open(&dir);
        let first = board.sensors.read();
        assert_eq!(first.cpu_usage, 0.0);
        assert_eq!(first.gpu_usage, None);
        assert_eq!(first.temp_c, Some(57.1));
        assert_eq!(first.cpu_khz, Some(1_800_000));
        assert_eq!(first.uptime_s, 4242);
        assert_eq!((first.memory.total_mb, first.memory.used_mb), (8064, 2048));

        put(
            dir.path(),
            "proc/stat",
            "cpu  175 0 100 825 0 0 0 0 0 0\ncpu0 175 0 100 825 0 0 0 0 0 0\n",
        );
        put(
            dir.path(),
            "sys/bus/platform/devices/1002000000.v3d/gpu_stats",
            "queue\ttimestamp\tjobs\truntime\nrender\t2000\t6\t350\n",
        );
        let second = board.sensors.read();
        assert_eq!(second.cpu_usage, 75.0);
        assert_eq!(second.core_usage, vec![75.0]);
        assert_eq!(second.gpu_usage, Some(25.0));
    }

    #[test]
    fn reads_the_slow_values() {
        let dir = fake_pi();
        let slow = open(&dir).sensors.read_slow();
        assert!(slow.throttle.unwrap().under_voltage_seen);
        assert!(!slow.throttle.unwrap().under_voltage);
        assert_eq!(slow.pmic.unwrap().input_v, Some(5.1));
        let ssd = slow.ssd.unwrap();
        assert_eq!(ssd.model, "Test SSD 256GB");
        assert_eq!(ssd.temp_c, Some(41.85));
        assert_eq!(ssd.pcie_gen, Some(3));
        assert!(slow.disk.unwrap().total_gb > 0.0);
    }

    #[test]
    fn every_percentage_survives_the_round_trip() {
        let dir = fake_pi();
        let mut board = open(&dir);
        for percent in 0..=100 {
            board.fan.set_speed(percent).unwrap();
            assert_eq!(board.fan.speed(), Some(percent));
        }
    }

    #[test]
    fn a_fan_without_tachometer_has_no_rpm() {
        let dir = fake_pi();
        let mut board = open(&dir);
        assert_eq!(board.fan.rpm(), None);
        put(dir.path(), "sys/class/hwmon/hwmon2/fan1_input", "2950\n");
        assert_eq!(board.fan.rpm(), Some(2950));
        put(dir.path(), "sys/class/hwmon/hwmon2/fan1_input", "0\n");
        board.fan.set_speed(0).unwrap();
        assert_eq!(board.fan.rpm(), Some(0));
    }

    #[test]
    fn release_picks_the_step_of_the_kernel() {
        let dir = fake_pi();
        let mut board = open(&dir);
        let state = dir
            .path()
            .join("sys/class/thermal/cooling_device0/cur_state");
        for (temp, step) in [
            (Some(40.0), "0"),
            (Some(57.0), "1"),
            (Some(70.0), "3"),
            (None, "4"),
        ] {
            board.fan.release(temp).unwrap();
            assert_eq!(read_text(&state).as_deref(), Some(step));
        }
    }

    #[test]
    fn works_on_a_machine_without_any_of_it() {
        let dir = tempfile::tempdir().unwrap();
        struct Nothing;
        impl Firmware for Nothing {
            fn query(&self, _: &[&str]) -> Option<String> {
                None
            }
        }
        let mut board = board_at(dir.path().to_owned(), Box::new(Nothing));
        assert!(!board.fan.present());
        assert!(board.fan.set_speed(50).is_err());
        assert!(board.fan.release(None).is_ok());
        assert!(board.clock.range().is_none());
        assert_eq!(board.sensors.read().temp_c, None);
        assert!(board.sensors.read_slow().pmic.is_none());
    }
}
