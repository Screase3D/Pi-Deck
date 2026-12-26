//! Looks for the usual troubles of a Raspberry Pi 5 with fixed rules. Works
//! without any assistant, and gives an assistant something to start with.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::alert::{Alert, AlertKind};
use crate::assistant::{Request, Rubbish};
use crate::boot::BootConfig;
use crate::services::{ServiceState, SystemFacts};
use crate::store::Config;
use crate::tweak::{Tweak, TweakState};
use crate::{Error, FanCurve, FanSetting, Profile, Result, Setting, Snapshot};

const DAY_MS: u64 = 24 * 3600 * 1000;
/// Seconds an optional unit may take.
const SLOW_START: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Problem,
    Warning,
    Hint,
}

/// Whether the user wants to see a finding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hidden {
    /// `Finding::id`
    pub id: String,
    /// Hidden as long as it is not worse than this. Nothing shows it again.
    pub from: Option<Severity>,
}

impl Hidden {
    pub fn validate(&self) -> Result<()> {
        let plain = !self.id.is_empty()
            && self.id.len() < 300
            && self.id.chars().all(|c| c.is_ascii_graphic() || c == ' ');
        if plain {
            Ok(())
        } else {
            Err(Error::invalid("not the id of a finding"))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    /// The kind, and what it is about if there can be several of them.
    pub id: String,
    /// The interface has its own words for each kind.
    pub kind: &'static str,
    pub severity: Severity,
    /// Numbers and names for the text.
    pub args: Map<String, Value>,
    /// In English, for the command line and the assistant.
    pub text: String,
    /// What would help.
    pub remedy: Option<Request>,
    /// The user does not want to hear about it.
    pub hidden: bool,
}

pub struct Situation<'a> {
    pub snapshot: &'a Snapshot,
    pub config: &'a Config,
    pub boot: BootConfig,
    pub alerts: &'a [Alert],
    pub facts: &'a SystemFacts,
}

fn finding(kind: &'static str, severity: Severity, args: Value, text: String) -> Finding {
    let args = match args {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    let about = args
        .get("unit")
        .or(args.get("name"))
        .and_then(Value::as_str);
    Finding {
        id: about.map_or(kind.to_owned(), |about| format!("{kind}:{about}")),
        kind,
        severity,
        args,
        text,
        remedy: None,
        hidden: false,
    }
}

impl Finding {
    fn remedy(mut self, request: Option<Request>) -> Self {
        self.remedy = request;
        self
    }
}

fn set(setting: Setting) -> Option<Request> {
    Some(Request::Set { setting })
}

/// The most urgent ones first.
pub fn check(s: &Situation) -> Vec<Finding> {
    let mut found = Vec::new();
    power(s, &mut found);
    heat(s, &mut found);
    storage(s, &mut found);
    system(s, &mut found);
    for one in &mut found {
        // Something that got worse shows up again.
        one.hidden = s
            .config
            .hidden
            .get(&one.id)
            .is_some_and(|from| one.severity >= *from);
    }
    found.sort_by_key(|f| (f.hidden, f.severity));
    found
}

fn recent(s: &Situation, kind: AlertKind) -> usize {
    let since = s.snapshot.time.saturating_sub(DAY_MS);
    s.alerts
        .iter()
        .filter(|a| a.kind == kind && a.time >= since)
        .count()
}

fn power(s: &Situation, found: &mut Vec<Finding>) {
    let throttle = s.snapshot.throttle.unwrap_or_default();
    let count = recent(s, AlertKind::UnderVoltage);
    if throttle.under_voltage || throttle.under_voltage_seen || count > 0 {
        // Better cable or supply is what really helps.
        let remedy = match s.config.profile {
            Profile::Turbo => set(Setting::Profile(Profile::Balanced)),
            _ => None,
        };
        found.push(
            finding(
                "under-voltage",
                Severity::Problem,
                json!({"now": throttle.under_voltage, "count": count, "volts": s.snapshot.power.input_v}),
                format!(
                    "The voltage dropped below 4.63 V{}. Cable, USB PD module or power bank cannot keep up.",
                    if throttle.under_voltage { " and is too low right now" } else { "" }
                ),
            )
            .remedy(remedy),
        );
    }
    if s.facts.kernel.iter().any(|l| l.contains("over-current")) {
        found.push(finding(
            "usb-current",
            Severity::Problem,
            json!({}),
            "A USB device draws more current than the port may deliver.".into(),
        ));
    }
}

fn heat(s: &Situation, found: &mut Vec<Finding>) {
    let throttle = s.snapshot.throttle.unwrap_or_default();
    let hottest = s
        .alerts
        .iter()
        .filter(|a| a.kind != AlertKind::UnderVoltage)
        .filter(|a| a.time >= s.snapshot.time.saturating_sub(DAY_MS))
        .filter_map(|a| a.temp_c)
        .chain(s.snapshot.temp_c)
        .fold(0.0, f32::max);
    let slowed = throttle.throttled || throttle.soft_limit || recent(s, AlertKind::Throttled) > 0;
    if hottest >= 78.0 || recent(s, AlertKind::Hot) > 0 || slowed {
        let cool = FanCurve::cool();
        let already = matches!(&s.config.fan, FanSetting::Custom { curve } if *curve == cool);
        found.push(
            finding(
                "heat",
                if slowed {
                    Severity::Problem
                } else {
                    Severity::Warning
                },
                json!({"temp": hottest.round(), "slowed": slowed, "cool": already}),
                format!(
                    "The deck reached {hottest:.0} °C in the last day{}.",
                    if slowed { " and slowed down" } else { "" }
                ),
            )
            .remedy(if s.snapshot.fan.present && !already {
                set(Setting::Fan(FanSetting::Custom { curve: cool }))
            } else {
                None
            }),
        );
    }
    let fan = &s.snapshot.fan;
    if !fan.present {
        found.push(finding(
            "no-fan",
            Severity::Warning,
            json!({}),
            "No controllable fan was found on the fan connector.".into(),
        ));
    } else if fan.rpm == Some(0) && fan.percent.is_some_and(|p| p >= 50) {
        found.push(finding(
            "fan-stuck",
            Severity::Problem,
            json!({"percent": fan.percent}),
            "The fan should turn but reports no movement.".into(),
        ));
    }
}

fn storage(s: &Situation, found: &mut Vec<Finding>) {
    if let Some(disk) = s.snapshot.disk.filter(|d| d.total_gb > 0.0) {
        let share = disk.free_gb / disk.total_gb;
        if share < 0.1 {
            found.push(
                finding(
                    "disk-full",
                    if share < 0.03 {
                        Severity::Problem
                    } else {
                        Severity::Warning
                    },
                    json!({"free": disk.free_gb.round()}),
                    format!("Only {:.0} GB are free.", disk.free_gb),
                )
                .remedy(Some(Request::Clean {
                    what: Rubbish::Downloads,
                })),
            );
        }
    }
    let troubled = |words: &[&str]| {
        s.facts
            .kernel
            .iter()
            .filter(|line| {
                let line = line.to_lowercase();
                words
                    .iter()
                    .all(|w| w.split('|').any(|one| line.contains(one)))
            })
            .count()
    };
    let nvme = troubled(&["nvme|pcieport", "timeout|error|reset"]);
    if nvme > 0 {
        let calmer = BootConfig {
            pcie_gen3: false,
            ..s.boot
        };
        found.push(
            finding(
                "ssd-errors",
                Severity::Problem,
                json!({"count": nvme, "gen3": s.boot.pcie_gen3}),
                format!("The kernel reports {nvme} errors of the SSD or its connection."),
            )
            .remedy(
                s.boot
                    .pcie_gen3
                    .then_some(Request::TryBoot { config: calmer }),
            ),
        );
    }
    let card = troubled(&["mmc|mmcblk", "error|timeout"]);
    if card > 0 {
        found.push(finding(
            "card-errors",
            Severity::Problem,
            json!({"count": card}),
            format!("The kernel reports {card} errors of the SD card."),
        ));
    }
    if let Some(ssd) = &s.snapshot.ssd {
        if ssd.temp_c.is_some_and(|t| t >= 70.0) {
            found.push(finding(
                "ssd-hot",
                Severity::Warning,
                json!({"temp": ssd.temp_c}),
                format!("The SSD is at {:.0} °C.", ssd.temp_c.unwrap_or_default()),
            ));
        }
    }
}

fn system(s: &Situation, found: &mut Vec<Finding>) {
    for unit in s.facts.failed.iter().take(5) {
        found.push(
            finding(
                "unit-failed",
                Severity::Warning,
                json!({"unit": unit.name, "description": unit.description}),
                format!("{} has failed ({}).", unit.name, unit.description),
            )
            .remedy(Some(Request::Restart {
                unit: unit.name.clone(),
            })),
        );
    }
    if !s.facts.disorder.is_empty() {
        let names = s.facts.disorder.join(", ");
        found.push(
            finding(
                "packages-broken",
                Severity::Problem,
                json!({"names": names}),
                format!(
                    "An installation was cut off ({names}). Until it is repaired, nothing can be \
                     installed, removed or updated."
                ),
            )
            .remedy(Some(Request::Repair)),
        );
    }
    for conflict in &s.facts.conflicts {
        found.push(finding(
            "address-conflict",
            Severity::Problem,
            json!({"name": conflict.address, "other": conflict.other}),
            format!(
                "Another device ({}) in the network has the address {} as well. The deck still \
                 gets into the internet, but others hardly reach it: SSH, remote access and the \
                 exchange with a phone time out. The router should reserve another address for \
                 the deck, then the network has to be connected again.",
                conflict.other, conflict.address
            ),
        ));
    }
    let memory = s.snapshot.memory;
    if memory.total_mb > 0 && memory.used_mb * 10 > memory.total_mb * 9 {
        found.push(finding(
            "memory-full",
            Severity::Warning,
            json!({"used": memory.used_mb, "total": memory.total_mb}),
            format!(
                "{} of {} MB memory are in use.",
                memory.used_mb, memory.total_mb
            ),
        ));
    }
    let killed = s
        .facts
        .kernel
        .iter()
        .rev()
        .find(|l| l.contains("Out of memory: Killed process"))
        .and_then(|l| Some(l.split_once('(')?.1.split_once(')')?.0.to_owned()));
    if let Some(name) = killed {
        found.push(finding(
            "out-of-memory",
            Severity::Warning,
            json!({"name": name}),
            format!("The memory was full, the kernel ended {name}."),
        ));
    }
    for unit in &s.facts.optional {
        if unit.enabled && unit.seconds >= SLOW_START {
            found.push(
                finding(
                    "slow-start",
                    Severity::Hint,
                    json!({"unit": unit.unit, "seconds": unit.seconds.round()}),
                    format!(
                        "{} took {:.0} s when the deck started, and it can do without it.",
                        unit.unit, unit.seconds
                    ),
                )
                .remedy(set(Setting::Service(ServiceState {
                    unit: unit.unit.clone(),
                    enabled: false,
                }))),
            );
        }
    }
    if !s.facts.missing.is_empty() {
        let names = s.facts.missing.join(", ");
        found.push(
            finding(
                "parts-missing",
                Severity::Hint,
                json!({"names": names}),
                format!("Pi-Deck can do more with these packages: {names}."),
            )
            .remedy(Some(Request::AddParts)),
        );
    }
    if s.facts.cuts_power == Some(false) {
        found.push(finding(
            "halt-draw",
            Severity::Hint,
            json!({}),
            "A deck that is switched off still draws about a watt, because the bootloader leaves \
             the power chip on. POWER_OFF_ON_HALT=1 and WAKE_ON_GPIO=0 in rpi-eeprom-config \
             change that. The user has to do this himself."
                .into(),
        ));
    }
    if s.facts.clock_synced == Some(false) && s.snapshot.uptime_s > 600 {
        let asks = s.facts.clock_asks != Some(false);
        found.push(
            finding(
                "time-unsynced",
                Severity::Hint,
                json!({"asks": asks}),
                "The time has not been set from the internet.".into(),
            )
            .remedy(if asks {
                None
            } else {
                set(Setting::Tweak(TweakState {
                    id: Tweak::InternetTime,
                    on: true,
                }))
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{FailedUnit, StartTime};
    use crate::snapshot::{Disk, Fan, Ssd, Throttle};

    fn calm() -> Snapshot {
        Snapshot {
            time: 10 * DAY_MS,
            uptime_s: 3600,
            temp_c: Some(50.0),
            fan: Fan {
                present: true,
                percent: Some(30),
                rpm: None,
            },
            ..Snapshot::default()
        }
    }

    fn kinds(
        snapshot: &Snapshot,
        config: &Config,
        boot: BootConfig,
        facts: &SystemFacts,
    ) -> Vec<Finding> {
        check(&Situation {
            snapshot,
            config,
            boot,
            alerts: &[],
            facts,
        })
    }

    #[test]
    fn a_healthy_deck_has_nothing_to_report() {
        let found = kinds(
            &calm(),
            &Config::default(),
            BootConfig::default(),
            &SystemFacts::default(),
        );
        assert_eq!(found, []);
    }

    #[test]
    fn offers_to_repair_what_was_cut_off() {
        let facts = SystemFacts {
            disorder: vec!["man-db".into()],
            clock_synced: Some(false),
            clock_asks: Some(false),
            ..SystemFacts::default()
        };
        let found = kinds(&calm(), &Config::default(), BootConfig::default(), &facts);
        assert_eq!(found[0].kind, "packages-broken");
        assert_eq!(found[0].remedy, Some(Request::Repair));
        assert_eq!(found[1].kind, "time-unsynced");
        assert!(found[1].remedy.is_some());
    }

    #[test]
    fn tells_who_else_has_the_address() {
        let facts = SystemFacts {
            conflicts: vec![crate::services::Conflict {
                address: "192.0.2.175".into(),
                other: "02:00:00:2F:8B:8E".into(),
            }],
            ..SystemFacts::default()
        };
        let found = check(&Situation {
            snapshot: &calm(),
            config: &Config::default(),
            boot: BootConfig::default(),
            alerts: &[],
            facts: &facts,
        });
        let one = found.iter().find(|f| f.kind == "address-conflict").unwrap();
        assert_eq!(one.id, "address-conflict:192.0.2.175");
        assert_eq!(one.severity, Severity::Problem);
        assert!(one.text.contains("02:00:00:2F:8B:8E"));
    }

    #[test]
    fn hides_what_the_user_knows_until_it_gets_worse() {
        let disk = |free_gb| Snapshot {
            disk: Some(Disk {
                total_gb: 100.0,
                free_gb,
            }),
            ..calm()
        };
        let mut config = Config::default();
        config.hidden.insert("disk-full".into(), Severity::Warning);
        let look = |snapshot: &Snapshot, config: &Config| {
            let facts = SystemFacts {
                failed: vec![FailedUnit {
                    name: "foo.service".into(),
                    description: "Foo".into(),
                }],
                ..SystemFacts::default()
            };
            kinds(snapshot, config, BootConfig::default(), &facts)
                .into_iter()
                .map(|f| (f.id, f.hidden))
                .collect::<Vec<_>>()
        };
        // The hidden ones come last.
        assert_eq!(
            look(&disk(8.0), &config),
            [
                ("unit-failed:foo.service".into(), false),
                ("disk-full".into(), true)
            ]
        );
        assert_eq!(look(&disk(1.0), &config)[0], ("disk-full".into(), false));
        config
            .hidden
            .insert("unit-failed:foo.service".into(), Severity::Warning);
        assert!(look(&disk(8.0), &config).iter().all(|(_, hidden)| *hidden));
    }

    #[test]
    fn finds_trouble_and_what_helps() {
        let snapshot = Snapshot {
            temp_c: Some(82.0),
            throttle: Some(Throttle::from_bits(0x50000)),
            disk: Some(Disk {
                total_gb: 100.0,
                free_gb: 5.0,
            }),
            ssd: Some(Ssd {
                pcie_gen: Some(3),
                ..Ssd::default()
            }),
            ..calm()
        };
        let facts = SystemFacts {
            failed: vec![FailedUnit {
                name: "foo.service".into(),
                description: "Foo".into(),
            }],
            optional: vec![StartTime {
                unit: "NetworkManager-wait-online.service".into(),
                seconds: 9.0,
                enabled: true,
            }],
            kernel: vec![
                "nvme nvme0: I/O tag 12 QID 3 timeout, aborting".into(),
                "Out of memory: Killed process 812 (chrome) total-vm:1kB".into(),
            ],
            ..SystemFacts::default()
        };
        let boot = BootConfig {
            pcie_gen3: true,
            ..BootConfig::default()
        };
        let config = Config {
            profile: Profile::Turbo,
            ..Config::default()
        };
        let found = kinds(&snapshot, &config, boot, &facts);
        let kinds: Vec<_> = found.iter().map(|f| f.kind).collect();
        assert_eq!(
            kinds,
            [
                "under-voltage",
                "ssd-errors",
                "heat",
                "disk-full",
                "unit-failed",
                "out-of-memory",
                "slow-start"
            ]
        );
        for f in &found {
            if let Some(remedy) = &f.remedy {
                assert!(remedy.validate().is_ok(), "{}", f.kind);
            }
        }
        assert_eq!(
            found[1].remedy,
            Some(Request::TryBoot {
                config: BootConfig::default()
            })
        );
    }
}
