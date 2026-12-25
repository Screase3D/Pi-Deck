//! What the assistant may do. The model never decides about that: every wish
//! arrives here as one of a few requests, and the level the user has chosen
//! says what happens with it.

use serde::{Deserialize, Serialize};

use crate::boot::BootConfig;
use crate::{Error, Result, Setting, catalog, now_ms, programs, services};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// No access at all.
    Off,
    /// Looks and explains.
    Read,
    /// Suggests changes, the user decides about each of them.
    #[default]
    Ask,
    /// Carries out what can be taken back and needs no restart.
    Auto,
}

/// What only costs space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rubbish {
    /// Installed packages that are still lying around as files.
    Downloads,
    /// Packages that came with others and are not needed any more.
    Orphans,
    /// Old messages of the system.
    Log,
    /// Settings of packages that are gone.
    Settings,
}

/// Everything that can be asked for, by the assistant and as a remedy of the
/// health check.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Request {
    Set {
        setting: Setting,
    },
    /// Restarts the deck once with these settings.
    TryBoot {
        config: BootConfig,
    },
    Install {
        id: String,
    },
    Remove {
        id: String,
    },
    /// Installs what Pi-Deck works with and what is not there.
    AddParts,
    /// Removes programs beyond the catalogue, see `programs::Pick`.
    Uninstall {
        ids: Vec<String>,
    },
    Undo {
        entry: i64,
    },
    /// Starts a failed unit again.
    Restart {
        unit: String,
    },
    StressTest {
        seconds: u32,
    },
    /// Installs all updates of the system. Cannot be taken back.
    Upgrade,
    /// Finishes installations that were cut off. Cannot be taken back.
    Repair,
    /// Makes room. Cannot be taken back.
    Clean {
        what: Rubbish,
    },
}

impl Request {
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Set { setting } => match setting {
                Setting::Profile(_)
                | Setting::Fan(_)
                | Setting::BaseWatts(_)
                | Setting::Service(_)
                | Setting::Tweak(_)
                | Setting::Hostname(_)
                | Setting::Timezone(_)
                | Setting::Ssh(_)
                | Setting::Session(_) => setting.validate(),
                other => Err(Error::invalid(format!(
                    "{} is for the user alone",
                    other.key()
                ))),
            },
            Self::TryBoot { config } => config.validate(),
            Self::Install { id } | Self::Remove { id } => catalog::find(id)
                .map(|_| ())
                .ok_or_else(|| Error::NotFound(format!("not in the catalogue: {id}"))),
            Self::Uninstall { ids } => programs::check_picks(ids),
            Self::Undo { .. }
            | Self::Upgrade
            | Self::Repair
            | Self::AddParts
            | Self::Clean { .. } => Ok(()),
            Self::Restart { unit } => {
                let plain = !unit.starts_with('-')
                    && unit.len() < 256
                    && unit
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "@._:-\\".contains(c));
                if plain {
                    Ok(())
                } else {
                    Err(Error::invalid("not the name of a unit"))
                }
            }
            Self::StressTest { seconds } if (60..=1800).contains(seconds) => Ok(()),
            Self::StressTest { .. } => Err(Error::invalid("a test takes 60 to 1800 seconds")),
        }
    }

    /// Can be taken back, needs no restart and never raises clock or voltage.
    /// `undone` is the value that taking something back would bring.
    pub fn harmless(&self, undone: Option<&Setting>) -> bool {
        let gentle = |setting: &Setting| match setting {
            Setting::Profile(_) | Setting::Fan(_) | Setting::BaseWatts(_) => true,
            Setting::Service(service) => services::OPTIONAL.contains(&service.unit.as_str()),
            _ => false,
        };
        match self {
            Self::Set { setting } => gentle(setting),
            Self::Undo { .. } => undone.is_some_and(gentle),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProposalState {
    /// The user has not decided yet.
    Waiting,
    Rejected,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: u32,
    /// Milliseconds since the Unix epoch.
    pub time: u64,
    pub request: Request,
    /// The assistant's own words.
    pub reason: String,
    pub state: ProposalState,
    pub error: Option<String>,
    /// Entry in the journal.
    pub entry: Option<i64>,
}

/// Suggestions of this run of the daemon.
#[derive(Default)]
pub struct Proposals {
    list: Vec<Proposal>,
    last: u32,
}

const KEPT: usize = 30;
/// Nobody reads more than that.
const WAITING: usize = 5;
const REASON_LENGTH: usize = 300;

impl Proposals {
    pub fn list(&self) -> &[Proposal] {
        &self.list
    }

    pub fn add(&mut self, request: Request, reason: &str) -> Result<Proposal> {
        let mut waiting = self
            .list
            .iter()
            .filter(|p| p.state == ProposalState::Waiting);
        if let Some(same) = waiting.clone().find(|p| p.request == request) {
            return Ok(same.clone());
        }
        if waiting.nth(WAITING - 1).is_some() {
            return Err(Error::Busy(
                "the user has not decided about the earlier suggestions yet".into(),
            ));
        }
        if self.list.len() == KEPT {
            let oldest = self
                .list
                .iter()
                .position(|p| p.state != ProposalState::Waiting)
                .unwrap_or(0);
            self.list.remove(oldest);
        }
        self.last += 1;
        let proposal = Proposal {
            id: self.last,
            time: now_ms(),
            request,
            // One line, so that it cannot pretend to be part of the interface.
            reason: reason
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(REASON_LENGTH)
                .collect(),
            state: ProposalState::Waiting,
            error: None,
            entry: None,
        };
        self.list.push(proposal.clone());
        Ok(proposal)
    }

    /// Takes a waiting suggestion, so that it is carried out only once.
    pub fn claim(&mut self, id: u32, accept: bool) -> Result<Proposal> {
        let proposal = self
            .list
            .iter_mut()
            .find(|p| p.id == id && p.state == ProposalState::Waiting)
            .ok_or_else(|| Error::NotFound(format!("no suggestion {id} is waiting")))?;
        proposal.state = if accept {
            ProposalState::Done
        } else {
            ProposalState::Rejected
        };
        Ok(proposal.clone())
    }

    pub fn settle(&mut self, id: u32, result: &std::result::Result<Option<i64>, String>) {
        if let Some(proposal) = self.list.iter_mut().find(|p| p.id == id) {
            match result {
                Ok(entry) => proposal.entry = *entry,
                Err(e) => {
                    proposal.state = ProposalState::Failed;
                    proposal.error = Some(e.clone());
                }
            }
        }
    }
}

/// Only units that have failed may be started again.
pub fn check_restart(unit: &str, failed: &[services::FailedUnit]) -> Result<()> {
    if failed.iter().any(|f| f.name == unit) {
        Ok(())
    } else {
        Err(Error::invalid(format!("{unit} has not failed")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::ServiceState;
    use crate::{FanSetting, Profile};

    fn set(setting: Setting) -> Request {
        Request::Set { setting }
    }

    #[test]
    fn the_assistant_cannot_reach_its_own_limits() {
        for setting in [
            Setting::Assistant(Level::Auto),
            Setting::WarnTemp(0),
            Setting::UpdateCheck(false),
            Setting::Version("9.9.9".into()),
            // Has to go through a trial start.
            Setting::Boot(BootConfig::default()),
        ] {
            assert!(set(setting).validate().is_err());
        }
        assert!(set(Setting::Profile(Profile::Quiet)).validate().is_ok());
        let unit = |unit: &str, enabled| {
            set(Setting::Service(ServiceState {
                unit: unit.into(),
                enabled,
            }))
        };
        assert!(unit("cups.service", false).validate().is_ok());
        assert!(unit("ssh.service", false).validate().is_err());
    }

    #[test]
    fn only_gentle_requests_run_by_themselves() {
        assert!(set(Setting::Fan(FanSetting::FollowProfile)).harmless(None));
        assert!(!Request::Install { id: "vlc".into() }.harmless(None));
        assert!(!Request::Upgrade.harmless(None));
        // Opens a door or changes what the user sees next.
        for setting in [
            Setting::Ssh(true),
            Setting::Session("pideck".into()),
            Setting::Hostname("deck".into()),
            Setting::Timezone("Europe/Berlin".into()),
        ] {
            assert!(set(setting.clone()).validate().is_ok());
            assert!(!set(setting).harmless(None));
        }
        assert!(set(Setting::Hostname("a b".into())).validate().is_err());
        assert!(
            !Request::Restart {
                unit: "foo.service".into()
            }
            .harmless(None)
        );
        let undo = Request::Undo { entry: 3 };
        assert!(!undo.harmless(None));
        assert!(undo.harmless(Some(&Setting::Profile(Profile::Quiet))));
        assert!(!undo.harmless(Some(&Setting::Boot(BootConfig::default()))));
    }

    #[test]
    fn suggestions_wait_for_the_user() {
        let mut all = Proposals::default();
        let first = all
            .add(set(Setting::Profile(Profile::Quiet)), "a\nb  c")
            .unwrap();
        assert_eq!(first.reason, "a b c");
        // Asking twice does not make two of them.
        let again = all.add(first.request.clone(), "please").unwrap();
        assert_eq!(again.id, first.id);
        for watts in 1..5 {
            all.add(set(Setting::BaseWatts(watts as f32)), "").unwrap();
        }
        assert!(all.add(set(Setting::BaseWatts(9.0)), "").is_err());

        assert_eq!(all.claim(1, true).unwrap().state, ProposalState::Done);
        assert!(all.claim(1, true).is_err(), "only once");
        all.settle(1, &Err("no".into()));
        assert_eq!(all.list()[0].state, ProposalState::Failed);
        assert_eq!(all.claim(2, false).unwrap().state, ProposalState::Rejected);
    }

    #[test]
    fn requests_have_a_stable_encoding() {
        let text = r#"{"do":"set","setting":{"key":"profile","value":"quiet"}}"#;
        let request: Request = serde_json::from_str(text).unwrap();
        assert_eq!(request, set(Setting::Profile(Profile::Quiet)));
        assert_eq!(serde_json::to_string(&request).unwrap(), text);
        assert!(serde_json::from_str::<Request>(r#"{"do":"shell","command":"id"}"#).is_err());
    }

    #[test]
    fn restarts_only_what_has_failed() {
        let failed = [services::FailedUnit {
            name: "foo.service".into(),
            ..Default::default()
        }];
        assert!(check_restart("foo.service", &failed).is_ok());
        assert!(check_restart("ssh.service", &failed).is_err());
        let odd = Request::Restart {
            unit: "--force".into(),
        };
        assert!(odd.validate().is_err());
    }
}
