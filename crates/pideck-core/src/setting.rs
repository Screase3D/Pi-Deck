//! Everything a user can change. A change is always "this setting gets this
//! value", so taking it back means applying the previous value.

use serde::{Deserialize, Serialize};

use crate::assistant::Level;
use crate::boot::BootConfig;
use crate::catalog::{AppState, Versions};
use crate::health::Hidden;
use crate::programs::{self, Bundle};
use crate::services::{self, ServiceState};
use crate::share::ShareState;
use crate::tweak::TweakState;
use crate::update::Channel;
use crate::{Error, FanCurve, Profile, Result, host};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum FanSetting {
    /// The curve belongs to the active profile.
    FollowProfile,
    /// The user drew a curve.
    Custom { curve: FanCurve },
    /// The kernel controls the fan, Pi-Deck keeps its hands off.
    Firmware,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "key", content = "value", rename_all = "kebab-case")]
pub enum Setting {
    Profile(Profile),
    Fan(FanSetting),
    /// Estimated draw of display, USB and SSD in watts. The Pi cannot measure it.
    BaseWatts(f32),
    UpdateChannel(Channel),
    /// Look for updates once a day.
    UpdateCheck(bool),
    /// Degrees from which on the deck warns, 0 for never.
    WarnTemp(u8),
    /// What the assistant may do.
    Assistant(Level),
    /// Whether a dispensable service starts by itself.
    Service(ServiceState),
    /// A switch that makes the system fit a handheld better.
    Tweak(TweakState),
    /// Whether a finding of the health check is shown.
    Hide(Hidden),
    Hostname(String),
    Timezone(String),
    /// Language of the system, such as `de_DE.UTF-8`.
    Language(String),
    /// Keyboard of the login screen and the console: `de`, or `de/nodeadkeys`
    /// with a variant.
    Keyboard(String),
    /// Rules for the radio of the Wi-Fi: `DE`, or empty for nothing chosen.
    WifiCountry(String),
    /// Access over SSH.
    Ssh(bool),
    /// What the login screen starts.
    Session(String),
    /// Who is logged in after switching on without a password. Empty for
    /// nobody.
    Autologin(String),
    /// Clock, voltage and other settings in `config.txt`.
    Boot(BootConfig),
    /// A program of the catalogue.
    App(AppState),
    /// Programs beyond the catalogue.
    Programs(Bundle),
    /// A shared folder of another computer.
    Share(ShareState),
    /// Packages of the system that got a new version. Cannot be taken back.
    Packages(Versions),
    /// Installed version of Pi-Deck itself.
    Version(String),
}

impl Setting {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Profile(_) => "profile",
            Self::Fan(_) => "fan",
            Self::BaseWatts(_) => "base-watts",
            Self::UpdateChannel(_) => "update-channel",
            Self::UpdateCheck(_) => "update-check",
            Self::WarnTemp(_) => "warn-temp",
            Self::Assistant(_) => "assistant",
            Self::Service(_) => "service",
            Self::Tweak(_) => "tweak",
            Self::Hide(_) => "hide",
            Self::Hostname(_) => "hostname",
            Self::Timezone(_) => "timezone",
            Self::Language(_) => "language",
            Self::Keyboard(_) => "keyboard",
            Self::WifiCountry(_) => "wifi-country",
            Self::Ssh(_) => "ssh",
            Self::Session(_) => "session",
            Self::Autologin(_) => "autologin",
            Self::Boot(_) => "boot",
            Self::App(_) => "app",
            Self::Programs(_) => "programs",
            Self::Share(_) => "share",
            Self::Packages(_) => "packages",
            Self::Version(_) => "version",
        }
    }

    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Fan(FanSetting::Custom { curve }) => curve.validate(),
            Self::Boot(config) => config.validate(),
            Self::Hide(hidden) => hidden.validate(),
            Self::Hostname(name) => host::check_hostname(name),
            Self::Timezone(zone) => host::check_timezone(zone),
            Self::Language(name) => host::check_language(name),
            Self::Keyboard(name) => host::check_keyboard(name),
            Self::WifiCountry(code) => host::check_country(code),
            Self::Session(id) => host::check_session(id),
            Self::Autologin(user) => host::check_user(user),
            Self::Programs(bundle) => programs::check_picks(&bundle.ids),
            Self::Service(service) => services::check_switchable(&service.unit),
            Self::BaseWatts(w) if !(0.0..=30.0).contains(w) => {
                Err(Error::invalid("the estimate must be 0 to 30 W"))
            }
            Self::WarnTemp(t) if *t != 0 && !(60..=85).contains(t) => {
                Err(Error::invalid("the limit must be 60 to 85 °C, or 0"))
            }
            Self::Version(v) => semver::Version::parse(v)
                .map(|_| ())
                .map_err(|_| Error::invalid(format!("not a version: {v}"))),
            _ => Ok(()),
        }
    }
}

/// Who asked for a change. Only used to label the journal, never for rights.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Ui,
    Cli,
    Ai,
    System,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ui => "ui",
            Self::Cli => "cli",
            Self::Ai => "ai",
            Self::System => "system",
        }
    }

    /// Unknown callers are labelled as command line.
    pub fn parse(name: &str) -> Self {
        match name {
            "ui" => Self::Ui,
            "ai" => Self::Ai,
            "system" => Self::System,
            _ => Self::Cli,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_have_a_stable_encoding() {
        // The journal keeps these strings for years, so they must not change.
        let cases = [
            (
                Setting::Profile(Profile::Quiet),
                r#"{"key":"profile","value":"quiet"}"#,
            ),
            (
                Setting::Fan(FanSetting::FollowProfile),
                r#"{"key":"fan","value":{"mode":"follow-profile"}}"#,
            ),
            (
                Setting::Fan(FanSetting::Custom {
                    curve: FanCurve::new(&[(40, 10), (80, 100)], 5),
                }),
                r#"{"key":"fan","value":{"mode":"custom","curve":{"points":[{"temp":40,"speed":10},{"temp":80,"speed":100}],"hysteresis":5}}}"#,
            ),
            (
                Setting::Boot(BootConfig {
                    arm_mhz: Some(2800),
                    voltage_mv: 30,
                    ..Default::default()
                }),
                r#"{"key":"boot","value":{"arm-mhz":2800,"voltage-mv":30,"pcie-gen3":false,"usb-full-current":false,"small-pages":false}}"#,
            ),
            (
                Setting::Version("0.1.0".into()),
                r#"{"key":"version","value":"0.1.0"}"#,
            ),
        ];
        for (setting, text) in cases {
            assert_eq!(serde_json::to_string(&setting).unwrap(), text);
            assert_eq!(serde_json::from_str::<Setting>(text).unwrap(), setting);
        }
    }

    #[test]
    fn checks_values() {
        assert!(Setting::BaseWatts(-1.0).validate().is_err());
        assert!(Setting::BaseWatts(f32::NAN).validate().is_err());
        assert!(Setting::BaseWatts(2.5).validate().is_ok());
        assert!(Setting::WarnTemp(90).validate().is_err());
        assert!(Setting::WarnTemp(0).validate().is_ok());
        assert!(Setting::Version("1; rm".into()).validate().is_err());
    }
}
