//! Collects what `docs/HARDWARE.md` asks for. Only reads, and leaves out
//! names and addresses, so the result can be shared.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::text::say;

fn read(path: impl AsRef<Path>) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    Some(text.trim_matches(['\0', '\n', ' ']).to_owned())
}

fn list(directory: &str, prefix: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(prefix))
        })
        .collect();
    found.sort();
    found
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let result = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&result.stdout).trim().to_owned();
    (result.status.success() && !text.is_empty()).then_some(text)
}

fn system() -> Option<String> {
    let release = read("/etc/os-release")?;
    let name = release
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))?
        .trim_matches('"')
        .to_owned();
    let raspberry = Path::new("/etc/rpi-issue").exists();
    Some(format!(
        "{name}, {}",
        if raspberry {
            "Raspberry Pi OS"
        } else {
            say("kein Raspberry Pi OS", "not Raspberry Pi OS")
        }
    ))
}

fn displays() -> Option<String> {
    let modes: Vec<String> = list("/sys/class/drm", "card")
        .into_iter()
        .filter(|p| read(p.join("status")).as_deref() == Some("connected"))
        .filter_map(|p| {
            let connector = p.file_name()?.to_string_lossy().into_owned();
            let mode = read(p.join("modes"))?.lines().next()?.to_owned();
            Some(format!("{connector}: {mode}"))
        })
        .collect();
    (!modes.is_empty()).then(|| modes.join(", "))
}

fn fans() -> Option<String> {
    let hwmon = list("/sys/class/hwmon", "hwmon")
        .into_iter()
        .find(|p| read(p.join("name")).as_deref() == Some("pwmfan"))?;
    let value = |file: &str| read(hwmon.join(file)).unwrap_or_else(|| "–".into());
    Some(format!(
        "pwm1 = {}, fan1_input = {}",
        value("pwm1"),
        value("fan1_input")
    ))
}

fn trips() -> Option<String> {
    let zone = Path::new("/sys/class/thermal/thermal_zone0");
    let trips: Vec<String> = (0..12)
        .filter_map(|n| {
            let kind = read(zone.join(format!("trip_point_{n}_type")))?;
            let temp: f32 = read(zone.join(format!("trip_point_{n}_temp")))?
                .parse()
                .ok()?;
            Some(format!("{kind} {} °C", temp / 1000.0))
        })
        .collect();
    let policy = read(zone.join("policy"))?;
    Some(format!("{policy}: {}", trips.join(", ")))
}

fn clock() -> Option<String> {
    let base = Path::new("/sys/devices/system/cpu/cpufreq/policy0");
    Some(format!(
        "{} – {} kHz, {}",
        read(base.join("cpuinfo_min_freq"))?,
        read(base.join("cpuinfo_max_freq"))?,
        read(base.join("scaling_governor"))?
    ))
}

/// Input devices that report several fingers.
fn touch() -> Option<String> {
    /// ABS_MT_POSITION_X in the bit mask of absolute axes.
    const MULTI_TOUCH: u32 = 0x35;
    let devices = read("/proc/bus/input/devices")?;
    let names: Vec<&str> = devices
        .split("\n\n")
        .filter(|block| {
            block
                .lines()
                .find_map(|l| l.strip_prefix("B: ABS="))
                .is_some_and(|mask| {
                    let words: Vec<u64> = mask
                        .split_whitespace()
                        .rev()
                        .filter_map(|w| u64::from_str_radix(w, 16).ok())
                        .collect();
                    let (word, bit) = (MULTI_TOUCH / 64, MULTI_TOUCH % 64);
                    words
                        .get(word as usize)
                        .is_some_and(|w| (w >> bit) & 1 == 1)
                })
        })
        .filter_map(|block| block.lines().find_map(|l| l.strip_prefix("N: Name=")))
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn ssd() -> Option<String> {
    let nvme = list("/sys/class/nvme", "nvme").into_iter().next()?;
    Some(format!(
        "{}, {}, x{}",
        read(nvme.join("model"))?,
        read(nvme.join("device/current_link_speed")).unwrap_or_else(|| "–".into()),
        read(nvme.join("device/current_link_width")).unwrap_or_else(|| "–".into()),
    ))
}

fn watchdog() -> Option<String> {
    let device = read("/sys/class/watchdog/watchdog0/identity")?;
    let setting = output(
        "systemctl",
        &["show", "-p", "RuntimeWatchdogUSec", "--value"],
    );
    Some(format!(
        "{device}, systemd: {}",
        setting.as_deref().unwrap_or("–")
    ))
}

fn programs() -> String {
    let found: Vec<&str> = [
        "kwin_wayland",
        "labwc",
        "ppsspp",
        "PPSSPPSDL",
        "retroarch",
        "moonlight-qt",
        "google-chrome",
        "chromium",
        "flatpak",
        "nvme",
    ]
    .into_iter()
    .filter(|name| {
        std::env::var_os("PATH")
            .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(name).exists()))
    })
    .collect();
    found.join(", ")
}

pub fn run() {
    let vc = |args: &[&str]| output("vcgencmd", args);
    let rows: [(&str, Option<String>); 19] = [
        (say("Modell", "Model"), read("/proc/device-tree/model")),
        ("System", system()),
        ("Kernel", read("/proc/sys/kernel/osrelease")),
        (
            say("Seitengröße", "Page size"),
            output("getconf", &["PAGESIZE"]),
        ),
        (
            "Bootloader",
            vc(&["bootloader_version"]).map(|t| t.lines().next().unwrap_or_default().to_owned()),
        ),
        (say("Anzeige", "Display"), displays()),
        (
            say("Sitzung", "Session"),
            Some(format!(
                "{} / {}",
                std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "–".into()),
                std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "–".into())
            )),
        ),
        (
            say("USB mit vollem Strom", "USB at full current"),
            vc(&["get_config", "usb_max_current_enable"]),
        ),
        (
            say("Eingangsspannung", "Input voltage"),
            vc(&["pmic_read_adc", "EXT5V_V"]),
        ),
        (say("Drosselung", "Throttling"), vc(&["get_throttled"])),
        (say("Takt", "Clock"), clock()),
        (say("Lüfter", "Fan"), fans()),
        (
            say("Lüfterstufen des Kernels", "Fan steps of the kernel"),
            trips(),
        ),
        ("Touch", touch()),
        ("SSD", ssd()),
        ("Watchdog", watchdog()),
        (
            "uinput",
            Some(Path::new("/dev/uinput").exists().to_string()),
        ),
        (
            say("Suspend-to-RAM", "Suspend to RAM"),
            read("/sys/power/mem_sleep").or_else(|| read("/sys/power/state")),
        ),
        (say("Programme", "Programs"), Some(programs())),
    ];
    println!(
        "| {} | {} |",
        say("Frage", "Question"),
        say("Ergebnis", "Result")
    );
    println!("|---|---|");
    for (name, value) in rows {
        let value = value
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| say("nicht gefunden", "not found").into())
            .replace('|', "\\|")
            .replace('\n', " ");
        println!("| {name} | {value} |");
    }
}
