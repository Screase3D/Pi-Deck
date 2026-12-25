//! The self test: goes through what has only been tried in the simulation and
//! says for each point whether it really works on this deck. The daemon asks
//! the hardware, the rules about the answers are here.

use serde::{Deserialize, Serialize};

use crate::snapshot::{Machine, Snapshot};
use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    /// The version that runs is the one that is installed.
    Software,
    /// Programs Pi-Deck works with.
    Parts,
    Sensors,
    Power,
    Fan,
    /// Changes the profile, looks at the clock and takes it back.
    Undo,
    /// Whether a trial start has ever worked.
    Trial,
    Watchdog,
    Ssd,
    /// Writes a file and reads it back.
    Disk,
    /// Whether the daemon reaches every file its switches need.
    Switches,
    /// Passwords are only for root.
    Secrets,
    Services,
    Packages,
    Time,
    Online,
    Shares,
    /// The usual health check.
    Health,
}

impl Check {
    pub const ALL: [Self; 18] = [
        Self::Software,
        Self::Parts,
        Self::Sensors,
        Self::Power,
        Self::Fan,
        Self::Undo,
        Self::Trial,
        Self::Watchdog,
        Self::Ssd,
        Self::Disk,
        Self::Switches,
        Self::Secrets,
        Self::Services,
        Self::Packages,
        Self::Time,
        Self::Online,
        Self::Shares,
        Self::Health,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::Parts => "parts",
            Self::Sensors => "sensors",
            Self::Power => "power",
            Self::Fan => "fan",
            Self::Undo => "undo",
            Self::Trial => "trial",
            Self::Watchdog => "watchdog",
            Self::Ssd => "ssd",
            Self::Disk => "disk",
            Self::Switches => "switches",
            Self::Secrets => "secrets",
            Self::Services => "services",
            Self::Packages => "packages",
            Self::Time => "time",
            Self::Online => "online",
            Self::Shares => "shares",
            Self::Health => "health",
        }
    }

    pub fn parse(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|c| c.name() == name)
            .ok_or_else(|| Error::invalid(format!("there is no check called {name}")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Passed,
    /// Works, but not as it should.
    Doubt,
    Failed,
    /// Not there on this deck, or not to be found out this way.
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub id: Check,
    pub outcome: Outcome,
    /// Readings and names, the same in every language.
    pub facts: String,
    /// One word the interface has a sentence for. Empty if all is well.
    pub reason: String,
}

/// An outcome with its reason, and the facts that led there.
pub type Verdict = (Outcome, &'static str, String);

impl Answer {
    pub fn new(id: Check, (outcome, reason, facts): Verdict) -> Self {
        Self {
            id,
            outcome,
            facts,
            reason: reason.into(),
        }
    }
}

use Outcome::{Doubt, Failed, Passed, Skipped};

fn shown<T>(value: Option<T>, text: impl FnOnce(T) -> String) -> String {
    value.map_or_else(|| "–".into(), text)
}

/// Two readings, a moment apart.
pub fn sensors(first: &Snapshot, second: &Snapshot) -> Verdict {
    let facts = [
        shown(second.temp_c, |t| format!("{t:.1} °C")),
        // Close to nothing is going on, so the highest clock is worth a word.
        match (second.cpu.mhz, second.cpu.max_mhz) {
            (Some(now), Some(max)) => format!("{now} / {max} MHz"),
            (now, _) => shown(now, |m| format!("{m} MHz")),
        },
        format!("CPU {:.0} %", second.cpu.usage),
        shown(second.gpu_usage, |g| format!("GPU {g:.0} %")),
        format!("{} / {} MB", second.memory.used_mb, second.memory.total_mb),
    ]
    .join(", ");
    if second.time <= first.time {
        return (Failed, "stands-still", facts);
    }
    if !second.temp_c.is_some_and(|t| (5.0..=100.0).contains(&t)) {
        return (Failed, "no-temperature", facts);
    }
    if second.cpu.mhz.is_none() || second.memory.total_mb == 0 || second.cpu.cores.is_empty() {
        return (Failed, "no-readings", facts);
    }
    if second.gpu_usage.is_none() {
        return (Doubt, "no-gpu", facts);
    }
    (Passed, "", facts)
}

/// A finding of the health check with what it is about, for the report.
pub fn finding(f: &crate::health::Finding) -> String {
    let word = |key: &str| f.args.get(key).and_then(|v| v.as_str());
    let about: Vec<String> = ["unit", "names", "name"]
        .into_iter()
        .filter_map(|key| word(key).map(str::to_owned))
        .chain(
            f.args
                .get("seconds")
                .and_then(serde_json::Value::as_f64)
                .map(|s| format!("{s} s")),
        )
        .collect();
    if about.is_empty() {
        f.kind.to_owned()
    } else {
        format!("{} ({})", f.kind, about.join(", "))
    }
}

pub fn power(s: &Snapshot) -> Verdict {
    let facts = [
        shown(s.power.input_v, |v| format!("{v:.2} V")),
        shown(s.power.total_w, |w| format!("{w:.1} W")),
        shown(s.power.cpu_w, |w| format!("CPU {w:.1} W")),
    ]
    .join(", ");
    let (Some(volts), Some(watts)) = (s.power.input_v, s.power.total_w) else {
        return (Failed, "no-sensor", facts);
    };
    if !(4.0..=5.6).contains(&volts) || !(0.5..=40.0).contains(&watts) {
        return (Failed, "implausible", facts);
    }
    match s.throttle {
        None => (Doubt, "no-throttle", facts),
        Some(t) if t.under_voltage || t.under_voltage_seen => (Doubt, "low-voltage", facts),
        Some(_) => (Passed, "", facts),
    }
}

/// What the fan did at full speed and at low speed: percent and turns.
#[derive(Clone, Copy, Debug, Default)]
pub struct FanStep {
    pub percent: Option<u8>,
    pub rpm: Option<u32>,
}

pub fn fan(present: bool, fast: FanStep, slow: FanStep) -> Verdict {
    if !present {
        return (Skipped, "no-fan", String::new());
    }
    let step = |s: FanStep| {
        let turns = s.rpm.map(|r| format!(" ({r}/min)")).unwrap_or_default();
        shown(s.percent, |p| format!("{p} %")) + &turns
    };
    let facts = format!("{} → {}", step(fast), step(slow));
    let follows = |s: FanStep, wanted: u8| s.percent.is_some_and(|p| p.abs_diff(wanted) <= 2);
    if !follows(fast, FAN_FAST) || !follows(slow, FAN_SLOW) {
        return (Failed, "not-followed", facts);
    }
    match (fast.rpm, slow.rpm) {
        // Without the wire for the speed only the user can tell.
        (None, _) | (_, None) => (Passed, "listen", facts),
        (Some(fast), Some(slow)) if fast > slow + 200 => (Passed, "", facts),
        _ => (Failed, "does-not-turn", facts),
    }
}

/// Percent for the two steps of the fan.
pub const FAN_FAST: u8 = 100;
pub const FAN_SLOW: u8 = 30;

pub fn ssd(machine: &Machine, s: &Snapshot) -> Verdict {
    let Some(ssd) = s.ssd.as_ref().filter(|_| machine.has_ssd) else {
        return (Skipped, "no-ssd", String::new());
    };
    let facts = [
        ssd.model.clone(),
        shown(ssd.pcie_gen, |g| format!("PCIe Gen {g}")),
        shown(ssd.temp_c, |t| format!("{t:.0} °C")),
    ]
    .join(", ");
    if ssd.pcie_gen.is_none() || ssd.temp_c.is_none() {
        return (Doubt, "no-readings", facts);
    }
    if ssd.temp_c.is_some_and(|t| t >= 70.0) {
        return (Doubt, "hot", facts);
    }
    (Passed, "", facts)
}

/// Megabytes per second, `None` if something else came back than was written.
pub fn disk(free_gb: f32, write: f32, read: Option<f32>) -> Verdict {
    let facts = format!(
        "{free_gb:.0} GB, ↓ {write:.0} MB/s, ↑ {} MB/s",
        shown(read, |r| format!("{r:.0}"))
    );
    if read.is_none() {
        return (Failed, "damaged", facts);
    }
    if free_gb < 5.0 {
        return (Doubt, "full", facts);
    }
    // An SD card reaches that, an SSD many times as much.
    if write < 15.0 {
        return (Doubt, "slow", facts);
    }
    (Passed, "", facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Cpu, Memory, Power, Ssd, Throttle};

    fn deck() -> Snapshot {
        Snapshot {
            time: 1000,
            temp_c: Some(51.2),
            gpu_usage: Some(3.0),
            cpu: Cpu {
                usage: 4.0,
                cores: vec![4.0; 4],
                mhz: Some(1500),
                ..Cpu::default()
            },
            memory: Memory {
                total_mb: 8000,
                used_mb: 1500,
            },
            power: Power {
                input_v: Some(5.08),
                cpu_w: Some(1.2),
                total_w: Some(6.4),
                ..Power::default()
            },
            throttle: Some(Throttle::default()),
            ..Snapshot::default()
        }
    }

    #[test]
    fn names_lead_back_to_the_check() {
        for check in Check::ALL {
            assert_eq!(Check::parse(check.name()).unwrap(), check);
            let json = serde_json::to_string(&check).unwrap();
            assert_eq!(json, format!("\"{}\"", check.name()));
        }
        assert!(Check::parse("nonsense").is_err());
    }

    #[test]
    fn readings_have_to_move_and_make_sense() {
        let first = deck();
        let mut second = deck();
        assert_eq!(sensors(&first, &second).1, "stands-still");
        second.time += 1000;
        let (outcome, reason, facts) = sensors(&first, &second);
        assert_eq!((outcome, reason), (Passed, ""));
        assert_eq!(facts, "51.2 °C, 1500 MHz, CPU 4 %, GPU 3 %, 1500 / 8000 MB");
        second.gpu_usage = None;
        assert_eq!(sensors(&first, &second).1, "no-gpu");
        second.temp_c = Some(-40.0);
        assert_eq!(sensors(&first, &second).0, Failed);
    }

    #[test]
    fn power_is_measured_and_enough() {
        let mut s = deck();
        assert_eq!(power(&s).0, Passed);
        s.throttle = Some(Throttle {
            under_voltage_seen: true,
            ..Throttle::default()
        });
        assert_eq!(power(&s).1, "low-voltage");
        s.power.input_v = Some(0.0);
        assert_eq!(power(&s).1, "implausible");
        s.power.input_v = None;
        assert_eq!(power(&s).1, "no-sensor");
    }

    #[test]
    fn a_fan_without_the_third_wire_needs_ears() {
        let step = |percent, rpm| FanStep {
            percent: Some(percent),
            rpm,
        };
        assert_eq!(fan(true, step(100, None), step(30, None)).1, "listen");
        let turning = fan(true, step(100, Some(6000)), step(30, Some(1900)));
        assert_eq!(turning.0, Passed);
        assert_eq!(turning.2, "100 % (6000/min) → 30 % (1900/min)");
        assert_eq!(
            fan(true, step(100, Some(0)), step(30, Some(0))).1,
            "does-not-turn"
        );
        // The kernel has pulled it back.
        assert_eq!(fan(true, step(49, None), step(49, None)).1, "not-followed");
        assert_eq!(fan(false, step(0, None), step(0, None)).0, Skipped);
    }

    #[test]
    fn storage_is_quick_and_honest() {
        assert_eq!(disk(180.0, 390.0, Some(410.0)).0, Passed);
        assert_eq!(disk(180.0, 390.0, None).1, "damaged");
        assert_eq!(disk(2.0, 390.0, Some(400.0)).1, "full");
        assert_eq!(disk(20.0, 8.0, Some(40.0)).1, "slow");

        let machine = Machine {
            has_ssd: true,
            ..Machine::default()
        };
        let mut s = deck();
        assert_eq!(ssd(&machine, &s).0, Skipped);
        s.ssd = Some(Ssd {
            model: "Example".into(),
            temp_c: Some(44.0),
            pcie_gen: Some(2),
        });
        assert_eq!(ssd(&machine, &s).2, "Example, PCIe Gen 2, 44 °C");
        assert_eq!(ssd(&machine, &s).0, Passed);
    }
}
