//! What Pi-Deck may do with systemd: look at it, start failed units again and
//! keep a few dispensable ones from starting.

use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Units every deck can do without. The assistant may switch these on its own
/// if the user allows that, and the health check talks about them.
pub const OPTIONAL: &[&str] = &[
    "NetworkManager-wait-online.service",
    "systemd-networkd-wait-online.service",
    "ModemManager.service",
    "cups.service",
    "cups-browsed.service",
    "triggerhappy.service",
];

/// Offered even if they are off, because a deck is better with them.
const USEFUL: &[&str] = &["fstrim.timer", "rpi-eeprom-update.service"];

/// Never offered, by the name without its ending: a deck without one of them
/// has no picture, no network, no sound, no protection or no way back. Some
/// have a page of their own.
const KEEP: &[&str] = &[
    "NetworkManager",
    "NetworkManager-dispatcher",
    "accounts-daemon",
    "apparmor",
    "bluetooth",
    "console-setup",
    "cron",
    "dbus",
    "dbus-broker",
    "display-manager",
    "dphys-swapfile",
    "firewalld",
    "gdm",
    "gdm3",
    "hciuart",
    "keyboard-setup",
    "kmod",
    "lightdm",
    "logrotate",
    "networking",
    "nftables",
    "polkit",
    "polkitd",
    "rtkit-daemon",
    "sddm",
    "seatd",
    "ssh",
    "sshd",
    "sshswitch",
    "udev",
    "udisks2",
    "ufw",
    "upower",
    "wpa_supplicant",
    "zramswap",
];
const KEEP_FAMILIES: &[&str] = &[
    "alsa-",
    "autovt@",
    "cloud-",
    "getty@",
    "netplan",
    "pideck",
    "plymouth",
    "raspberrypi-",
    "rpi-",
    "serial-getty@",
    "systemd-",
    "udev-",
    "user@",
];
const ENDINGS: [&str; 4] = ["service", "socket", "timer", "path"];

/// A service on the page that switches them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub unit: String,
    /// In its own words.
    pub about: String,
    pub enabled: bool,
    pub active: bool,
    /// Seconds it took at the last start.
    pub seconds: f32,
    /// Memory only it uses, in bytes.
    pub memory: u64,
    pub useful: bool,
}

/// Whether an optional unit starts by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceState {
    pub unit: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedUnit {
    #[serde(rename = "unit")]
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// How long an optional unit held up the start.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StartTime {
    pub unit: String,
    pub seconds: f32,
    pub enabled: bool,
}

/// Collected for the health check. Takes a moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SystemFacts {
    pub failed: Vec<FailedUnit>,
    pub optional: Vec<StartTime>,
    /// Seconds from the kernel to a finished start.
    pub startup_s: Option<f32>,
    /// Warnings and errors of the kernel since the start.
    pub kernel: Vec<String>,
    pub clock_synced: Option<bool>,
    /// Whether anything here asks the internet for the time.
    pub clock_asks: Option<bool>,
    /// Whether switching off really cuts the power, `None` if unknown.
    pub cuts_power: Option<bool>,
    /// Packages Pi-Deck works with that are not installed.
    pub missing: Vec<String>,
    /// Why no program can be installed at the moment: packages that were left
    /// in the middle, or what apt says.
    pub disorder: Vec<String>,
    /// Addresses of the deck that somebody else in the network has as well.
    pub conflicts: Vec<Conflict>,
}

/// NetworkManager notices it when the other one says something. After that it
/// leaves the address, but no direct way into the own network, and nobody
/// there reaches the deck any more. `90-pideck-address.conf` prevents it from
/// the next connection on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Conflict {
    pub address: String,
    /// The hardware address of the other one.
    pub other: String,
}

/// The last word about each address, in the order of the journal.
fn parse_conflicts(text: &str) -> Vec<Conflict> {
    let mut found: Vec<Conflict> = Vec::new();
    for line in text.lines() {
        let Some((_, rest)) = line.split_once("conflict detected for IP address ") else {
            continue;
        };
        let Some((address, other)) = rest.trim().split_once(" with host ") else {
            continue;
        };
        if address.parse::<std::net::IpAddr>().is_err() {
            continue;
        }
        let other: String = other
            .chars()
            .take_while(|c| c.is_ascii_hexdigit() || *c == ':')
            .collect();
        found.retain(|c| c.address != address);
        found.push(Conflict {
            address: address.into(),
            other,
        });
    }
    found
}

/// Whether neighbours are reached without the router, from `/proc/net/route`.
/// Its numbers have the order of the bytes in memory.
fn has_direct_way(address: &str, table: &str) -> bool {
    let Ok(address) = address.parse::<std::net::Ipv4Addr>() else {
        return true;
    };
    let own = u32::from_ne_bytes(address.octets());
    table.lines().skip(1).any(|line| {
        let fields: Vec<_> = line.split_whitespace().collect();
        let number = |at: usize| {
            fields
                .get(at)
                .and_then(|text| u32::from_str_radix(text, 16).ok())
        };
        match (number(1), number(2), number(7)) {
            (Some(to), Some(0), Some(mask)) => mask != 0 && mask != u32::MAX && own & mask == to,
            _ => false,
        }
    })
}

/// Only an address of this computer can be used for that. Nothing is sent.
fn is_own(address: &str) -> bool {
    address
        .parse::<std::net::IpAddr>()
        .is_ok_and(|a| std::net::UdpSocket::bind((a, 0)).is_ok())
}

pub trait Services: Send + Sync {
    fn facts(&self) -> SystemFacts;
    fn failed(&self) -> Vec<FailedUnit>;
    /// `None` if the unit does not exist.
    fn enabled(&self, unit: &str) -> Option<bool>;
    fn set_enabled(&self, unit: &str, enabled: bool) -> Result<()>;
    fn restart(&self, unit: &str) -> Result<()>;
    /// What can be switched. `also` are units somebody has switched before,
    /// they stay on the list when they are off.
    fn units(&self, also: &[String]) -> Vec<Unit>;
}

/// Refuses what the deck needs, so nobody locks himself out.
pub fn check_switchable(unit: &str) -> Result<()> {
    if OPTIONAL.contains(&unit) || USEFUL.contains(&unit) {
        return Ok(());
    }
    let refused = || {
        Err(Error::invalid(format!(
            "{unit} is not among the services that can be switched off"
        )))
    };
    let Some((name, ending)) = unit.rsplit_once('.') else {
        return refused();
    };
    let plain = unit.len() < 256
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !name.ends_with('@')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@._:-\\".contains(c));
    let stays = KEEP.contains(&name) || KEEP_FAMILIES.iter().any(|f| name.starts_with(f));
    if plain && ENDINGS.contains(&ending) && !stays {
        Ok(())
    } else {
        refused()
    }
}

/// Units that would start this one again: `cups.socket` for `cups.service`.
fn companions(unit: &str) -> Vec<String> {
    match unit.strip_suffix(".service") {
        Some(name) => ENDINGS[1..]
            .iter()
            .map(|ending| format!("{name}.{ending}"))
            .collect(),
        None => Vec::new(),
    }
}

/// The real thing. The daemon runs as root, systemd does the work.
pub struct Systemd;

fn output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .env("LC_ALL", "C")
        .env_remove("NOTIFY_SOCKET")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn order(args: &[&str]) -> Result<()> {
    let output = Command::new("systemctl")
        .env("LC_ALL", "C")
        .env_remove("NOTIFY_SOCKET")
        // Some have a script for the init system of old times as well. Its
        // links are in places closed to the daemon, and nobody looks at them.
        .env("SYSTEMCTL_SKIP_SYSV", "1")
        .arg("--quiet")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::Failed(format!("systemctl: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    Err(Error::Failed(
        text.lines()
            .next()
            .unwrap_or("systemctl does not say why")
            .into(),
    ))
}

impl Systemd {
    /// Which of the dispensable units there are.
    pub fn optional(&self) -> Vec<StartTime> {
        let mut show = vec![
            "show",
            "--property=Id,LoadState,UnitFileState,ExecMainStartTimestampMonotonic,\
             ExecMainExitTimestampMonotonic",
            "--",
        ];
        show.extend(OPTIONAL);
        output("systemctl", &show)
            .map(|text| parse_optional(&text))
            .unwrap_or_default()
    }

    /// Companions of a unit that exist and are in this state.
    fn companions(&self, unit: &str, state: &str) -> Vec<String> {
        let names = companions(unit);
        if names.is_empty() {
            return names;
        }
        let mut show = vec!["show", "--property=Id,UnitFileState", "--"];
        show.extend(names.iter().map(String::as_str));
        let text = output("systemctl", &show).unwrap_or_default();
        blocks(&text)
            .filter(|get| get("UnitFileState") == state)
            .map(|get| get("Id").to_owned())
            .collect()
    }
}

impl Services for Systemd {
    fn facts(&self) -> SystemFacts {
        let kernel = output(
            "journalctl",
            &[
                "--dmesg",
                "--boot",
                "--priority=warning",
                "--output=cat",
                "--no-pager",
                "--lines=500",
            ],
        );
        let routes = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
        let conflicts = output(
            "journalctl",
            &[
                "--unit=NetworkManager",
                "--boot",
                "--grep=conflict detected for IP address",
                "--output=cat",
                "--no-pager",
                "--lines=20",
            ],
        );
        let clock = |property: &str| {
            let property = format!("--property={property}");
            output("timedatectl", &["show", &property, "--value"]).map(|text| text.trim() == "yes")
        };
        SystemFacts {
            failed: self.failed(),
            optional: self.optional(),
            startup_s: output(
                "systemctl",
                &["show", "--property=FinishTimestampMonotonic", "--value"],
            )
            .and_then(|text| text.trim().parse::<f32>().ok())
            .filter(|us| *us > 0.0)
            .map(|us| us / 1e6),
            kernel: kernel
                .map(|text| text.lines().map(str::to_owned).collect())
                .unwrap_or_default(),
            clock_synced: clock("NTPSynchronized"),
            clock_asks: clock("NTP"),
            cuts_power: None,
            missing: Vec::new(),
            disorder: Vec::new(),
            conflicts: conflicts
                .map(|text| parse_conflicts(&text))
                .unwrap_or_default()
                .into_iter()
                .filter(|c| is_own(&c.address) && !has_direct_way(&c.address, &routes))
                .collect(),
        }
    }

    fn failed(&self) -> Vec<FailedUnit> {
        output(
            "systemctl",
            &["list-units", "--failed", "--output=json", "--no-pager"],
        )
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
    }

    fn enabled(&self, unit: &str) -> Option<bool> {
        let text = output(
            "systemctl",
            &["show", "--property=UnitFileState", "--value", "--", unit],
        )?;
        match text.trim() {
            "" => None,
            state => Some(state.starts_with("enabled")),
        }
    }

    fn set_enabled(&self, unit: &str, enabled: bool) -> Result<()> {
        let (verb, other, now) = if enabled {
            ("enable", "disabled", "start")
        } else {
            ("disable", "enabled", "stop")
        };
        let mut units = self.companions(unit, other);
        units.push(unit.to_owned());
        let names = units.iter().map(String::as_str);
        order(
            &[verb, "--"]
                .into_iter()
                .chain(names.clone())
                .collect::<Vec<_>>(),
        )?;
        // Some take their time, and one of them waits for the network.
        let at_once = [now, "--no-block", "--"].into_iter().chain(names);
        if let Err(e) = order(&at_once.collect::<Vec<_>>()) {
            tracing::warn!("{unit} only follows with the next start: {e}");
        }
        Ok(())
    }

    fn units(&self, also: &[String]) -> Vec<Unit> {
        let files = output(
            "systemctl",
            &[
                "list-unit-files",
                "--type=service,socket,timer",
                "--output=json",
                "--no-pager",
            ],
        )
        .and_then(|text| serde_json::from_str::<Vec<UnitFile>>(&text).ok())
        .unwrap_or_default();
        let names = choose(&files, also);
        if names.is_empty() {
            return Vec::new();
        }
        let mut show = vec![
            "show",
            "--property=Id,Description,LoadState,ActiveState,UnitFileState,ControlGroup,\
             InactiveExitTimestampMonotonic,ActiveEnterTimestampMonotonic,\
             InactiveEnterTimestampMonotonic",
            "--",
        ];
        show.extend(names.iter().map(String::as_str));
        let text = output("systemctl", &show).unwrap_or_default();
        parse_units(&text, &memory_of)
    }

    fn restart(&self, unit: &str) -> Result<()> {
        order(&["restart", "--", unit])
    }
}

#[derive(Debug, Deserialize)]
struct UnitFile {
    unit_file: String,
    state: String,
}

/// What is worth a line on the page.
fn choose(files: &[UnitFile], also: &[String]) -> Vec<String> {
    let mut names: Vec<String> = files
        .iter()
        .filter(|f| match f.state.as_str() {
            "enabled" => true,
            "disabled" => {
                let name = f.unit_file.as_str();
                OPTIONAL.contains(&name) || USEFUL.contains(&name) || also.iter().any(|a| a == name)
            }
            _ => false,
        })
        .map(|f| f.unit_file.clone())
        .filter(|name| check_switchable(name).is_ok())
        .collect();
    // They are switched together with their service.
    let services = names.clone();
    names.retain(|name| {
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem);
        name.ends_with(".service") || !services.contains(&format!("{stem}.service"))
    });
    names.sort_unstable();
    names.dedup();
    names
}

/// The answers of `systemctl show` for several units, one after the other.
fn blocks<'a>(text: &'a str) -> impl Iterator<Item = impl Fn(&str) -> &'a str> {
    text.split("\n\n").map(|block| {
        move |key: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
                .unwrap_or_default()
        }
    })
}

fn parse_units(text: &str, memory: &dyn Fn(&str) -> u64) -> Vec<Unit> {
    blocks(text)
        .filter(|get| get("LoadState") == "loaded")
        .map(|get| {
            let time = |key: &str| get(key).parse::<u64>().unwrap_or(0);
            let begun = time("InactiveExitTimestampMonotonic");
            // Some are done at once, others stay.
            let ready = [
                time("ActiveEnterTimestampMonotonic"),
                time("InactiveEnterTimestampMonotonic"),
            ]
            .into_iter()
            .filter(|t| begun > 0 && *t >= begun)
            .min()
            .unwrap_or(begun);
            let unit = get("Id").to_owned();
            let active = get("ActiveState") == "active";
            Unit {
                about: get("Description").to_owned(),
                enabled: get("UnitFileState").starts_with("enabled"),
                active,
                seconds: if unit.ends_with(".service") {
                    (ready - begun) as f32 / 1e6
                } else {
                    0.0
                },
                memory: match get("ControlGroup") {
                    "" => 0,
                    group => memory(group),
                },
                useful: USEFUL.contains(&unit.as_str()),
                unit,
            }
        })
        .collect()
}

/// Memory nobody else uses. The kernel of the Pi does not count it for whole
/// services, so the processes are asked one by one.
fn memory_of(group: &str) -> u64 {
    let list = format!("/sys/fs/cgroup{group}/cgroup.procs");
    std::fs::read_to_string(list)
        .unwrap_or_default()
        .lines()
        .filter(|pid| pid.parse::<u32>().is_ok())
        .filter_map(|pid| std::fs::read_to_string(format!("/proc/{pid}/status")).ok())
        .filter_map(|status| {
            status
                .lines()
                .find_map(|l| l.strip_prefix("RssAnon:"))?
                .trim()
                .trim_end_matches(" kB")
                .parse::<u64>()
                .ok()
        })
        .sum::<u64>()
        * 1024
}

/// Reads the blocks of `systemctl show` for several units.
fn parse_optional(text: &str) -> Vec<StartTime> {
    text.split("\n\n")
        .filter_map(|block| {
            let get = |key: &str| {
                block
                    .lines()
                    .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            };
            if get("LoadState")? != "loaded" {
                return None;
            }
            let time = |key| get(key).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let begun = time("ExecMainStartTimestampMonotonic");
            let ended = time("ExecMainExitTimestampMonotonic");
            Some(StartTime {
                unit: get("Id")?.to_owned(),
                seconds: ended.saturating_sub(begun) as f32 / 1e6,
                enabled: get("UnitFileState").is_some_and(|s| s.starts_with("enabled")),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_who_has_the_same_address() {
        let text = "<info>  [1.2] device (wlan0): conflict detected for IP address 192.0.2.175 with host 02:00:00:2F:8B:8E\n\
            <info>  [1.3] device (wlan0): state change: secondaries -> activated\n\
            <info>  [1.4] device (wlan0): conflict detected for IP address nonsense with host 02:00:00:2F:8B:8E\n\
            <info>  [1.5] device (wlan0): conflict detected for IP address 192.0.2.175 with host 02:00:00:2F:8B:8F\n";
        assert_eq!(
            parse_conflicts(text),
            [Conflict {
                address: "192.0.2.175".into(),
                other: "02:00:00:2F:8B:8F".into(),
            }]
        );
        let table = |lines: &str| {
            format!(
                "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n{lines}"
            )
        };
        let default = "wlan0\t00000000\t010200C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";
        let direct = "wlan0\t000200C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n";
        assert!(!has_direct_way("192.0.2.175", &table(default)));
        assert!(has_direct_way(
            "192.0.2.175",
            &table(&format!("{default}{direct}"))
        ));
        assert!(!has_direct_way(
            "198.51.100.5",
            &table(&format!("{default}{direct}"))
        ));
        assert!(is_own("127.0.0.1"));
        assert!(!is_own("192.0.2.175"));
    }

    #[test]
    fn reads_how_long_units_took() {
        let text = "Id=NetworkManager-wait-online.service\nLoadState=loaded\n\
            UnitFileState=enabled\nExecMainStartTimestampMonotonic=6000000\n\
            ExecMainExitTimestampMonotonic=13500000\n\n\
            Id=cups.service\nLoadState=not-found\nUnitFileState=\n\
            ExecMainStartTimestampMonotonic=0\nExecMainExitTimestampMonotonic=0\n";
        assert_eq!(
            parse_optional(text),
            [StartTime {
                unit: "NetworkManager-wait-online.service".into(),
                seconds: 7.5,
                enabled: true,
            }]
        );
    }

    #[test]
    fn reads_failed_units() {
        let text = r#"[{"unit":"foo.service","load":"loaded","active":"failed","sub":"failed","description":"Foo"}]"#;
        let units: Vec<FailedUnit> = serde_json::from_str(text).unwrap();
        assert_eq!(units[0].name, "foo.service");
        assert_eq!(units[0].description, "Foo");
    }

    #[test]
    fn nobody_locks_himself_out() {
        for unit in [
            "cups.service",
            "systemd-networkd-wait-online.service",
            "rpi-eeprom-update.service",
            "docker.service",
            "apt-daily.timer",
            "syncthing@deck.service",
        ] {
            assert!(check_switchable(unit).is_ok(), "{unit}");
        }
        for unit in [
            "NetworkManager.service",
            "ssh.service",
            "ssh.socket",
            "sddm.service",
            "pideckd.service",
            "systemd-logind.service",
            "getty@tty1.service",
            "dbus.socket",
            "syncthing@.service",
            "multi-user.target",
            "home.mount",
            "--now.service",
            "a b.service",
            "../x.service",
            "",
        ] {
            assert!(check_switchable(unit).is_err(), "{unit}");
        }
    }

    #[test]
    fn chooses_what_can_be_switched() {
        let file = |name: &str, state: &str| UnitFile {
            unit_file: name.into(),
            state: state.into(),
        };
        let files = [
            file("cups.service", "enabled"),
            file("cups.socket", "enabled"),
            file("apt-daily.timer", "enabled"),
            file("fstrim.timer", "disabled"),
            file("docker.service", "disabled"),
            file("nginx.service", "disabled"),
            file("ssh.service", "enabled"),
            file("man-db.service", "static"),
            file("getty@.service", "enabled"),
        ];
        assert_eq!(
            choose(&files, &["docker.service".into(), "gone.service".into()]),
            [
                "apt-daily.timer",
                "cups.service",
                "docker.service",
                "fstrim.timer"
            ]
        );
        assert_eq!(
            companions("cups.service"),
            ["cups.socket", "cups.timer", "cups.path"]
        );
        assert!(companions("apt-daily.timer").is_empty());
    }

    #[test]
    fn reads_what_services_take() {
        let text = "Id=cups.service\nDescription=CUPS Scheduler\nLoadState=loaded\nActiveState=active\n\
            UnitFileState=enabled\nControlGroup=/system.slice/cups.service\n\
            InactiveExitTimestampMonotonic=9000000\nActiveEnterTimestampMonotonic=9250000\n\
            InactiveEnterTimestampMonotonic=0\n\n\
            Id=e2scrub_reap.service\nDescription=Remove Stale\nLoadState=loaded\nActiveState=inactive\n\
            UnitFileState=disabled\nControlGroup=\nInactiveExitTimestampMonotonic=7000000\n\
            ActiveEnterTimestampMonotonic=0\nInactiveEnterTimestampMonotonic=8500000\n\n\
            Id=gone.service\nLoadState=not-found\n";
        let units = parse_units(text, &|group| group.len() as u64);
        assert_eq!(units.len(), 2);
        assert!(units[0].active && units[0].enabled);
        assert_eq!(units[0].seconds, 0.25);
        assert_eq!(units[0].memory, 26);
        assert_eq!(units[1].seconds, 1.5);
        assert_eq!(units[1].memory, 0);
        assert!(!units[1].enabled);
    }
}
