//! What Pi-Deck may do with systemd: look at it, start failed units again and
//! keep a few dispensable ones from starting.

use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Units a deck can do without. Nothing else can be switched off, so nobody
/// locks himself out by turning off the network.
pub const OPTIONAL: &[&str] = &[
    "NetworkManager-wait-online.service",
    "systemd-networkd-wait-online.service",
    "ModemManager.service",
    "cups.service",
    "cups-browsed.service",
    "triggerhappy.service",
];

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
    /// Whether switching off really cuts the power, `None` if unknown.
    pub cuts_power: Option<bool>,
}

pub trait Services: Send + Sync {
    fn facts(&self) -> SystemFacts;
    fn failed(&self) -> Vec<FailedUnit>;
    /// `None` if the unit does not exist.
    fn enabled(&self, unit: &str) -> Option<bool>;
    fn set_enabled(&self, unit: &str, enabled: bool) -> Result<()>;
    fn restart(&self, unit: &str) -> Result<()>;
}

pub fn check_optional(unit: &str) -> Result<()> {
    if OPTIONAL.contains(&unit) {
        Ok(())
    } else {
        Err(Error::invalid(format!(
            "{unit} is not among the services that can be switched off"
        )))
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
            clock_synced: output(
                "timedatectl",
                &["show", "--property=NTPSynchronized", "--value"],
            )
            .map(|text| text.trim() == "yes"),
            cuts_power: None,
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
        order(&[if enabled { "enable" } else { "disable" }, "--", unit])
    }

    fn restart(&self, unit: &str) -> Result<()> {
        order(&["restart", "--", unit])
    }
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
    fn only_dispensable_units_can_be_switched_off() {
        assert!(check_optional("cups.service").is_ok());
        for unit in ["NetworkManager.service", "ssh.service", "--now", ""] {
            assert!(check_optional(unit).is_err());
        }
    }
}
