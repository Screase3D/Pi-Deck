//! Wording in German and English.

use std::sync::OnceLock;

use pideck_core::alert::{Alert, AlertKind};
use pideck_core::assistant::Level;
use pideck_core::boot::BootConfig;
use pideck_core::stress::Verdict;
use pideck_core::update::Channel;
use pideck_core::{FanSetting, Profile, Setting, now_ms};

fn german() -> bool {
    static GERMAN: OnceLock<bool> = OnceLock::new();
    *GERMAN.get_or_init(|| {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .is_some_and(|value| value.starts_with("de"))
    })
}

pub fn say(de: &'static str, en: &'static str) -> &'static str {
    if german() { de } else { en }
}

pub fn decimal(value: f32, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    if german() {
        text.replace('.', ",")
    } else {
        text
    }
}

pub fn profile(profile: Profile) -> &'static str {
    match profile {
        Profile::Quiet => say("Leise", "Quiet"),
        Profile::Balanced => "Balance",
        Profile::Turbo => "Turbo",
    }
}

pub fn fan(setting: &FanSetting) -> &'static str {
    match setting {
        FanSetting::FollowProfile => say("Kurve folgt dem Profil", "Curve follows the profile"),
        FanSetting::Custom { .. } => say("Eigene Kurve", "Custom curve"),
        FanSetting::Firmware => say(
            "Der Kernel regelt den Lüfter",
            "The kernel controls the fan",
        ),
    }
}

pub fn describe(setting: &Setting) -> String {
    match setting {
        Setting::Profile(p) => format!("{} {}", say("Profil", "Profile"), profile(*p)),
        Setting::Fan(f) => format!("{}: {}", say("Lüfter", "Fan"), fan(f)),
        Setting::BaseWatts(w) => format!(
            "{} {} W",
            say("Schätzung Display und USB", "Estimate for display and USB"),
            decimal(*w, 1)
        ),
        Setting::UpdateChannel(Channel::Stable) => {
            say("Updates: fertige Versionen", "Updates: finished versions").into()
        }
        Setting::UpdateChannel(Channel::Beta) => {
            say("Updates: auch Vorabversionen", "Updates: also previews").into()
        }
        Setting::UpdateCheck(on) => format!(
            "{} {}",
            say("Täglich nach Updates sehen:", "Look for updates daily:"),
            if *on {
                say("an", "on")
            } else {
                say("aus", "off")
            }
        ),
        Setting::WarnTemp(0) => say("Keine Temperaturwarnung", "No temperature warning").into(),
        Setting::WarnTemp(limit) => {
            format!("{} {limit} °C", say("Warnung ab", "Warning from"))
        }
        Setting::Assistant(l) => format!("{}: {}", say("Assistent", "Assistant"), level(*l)),
        Setting::Service(service) => format!(
            "{} {}",
            service.unit,
            if service.enabled {
                say("startet mit", "starts by itself")
            } else {
                say("startet nicht mehr mit", "no longer starts by itself")
            }
        ),
        Setting::Tweak(tweak) => format!(
            "{} {}",
            tweak.id.name(),
            if tweak.on {
                say("an", "on")
            } else {
                say("aus", "off")
            }
        ),
        Setting::Hide(hidden) => format!(
            "{} {}",
            hidden.id,
            if hidden.from.is_some() {
                say("ausgeblendet", "hidden")
            } else {
                say("wieder zu sehen", "shown again")
            }
        ),
        Setting::Hostname(name) => format!("{} {name}", say("Rechnername", "Host name")),
        Setting::Timezone(zone) => format!("{} {zone}", say("Zeitzone", "Time zone")),
        Setting::Language(name) => format!("{} {name}", say("Sprache", "Language")),
        Setting::Keyboard(name) => format!("{} {name}", say("Tastatur", "Keyboard")),
        Setting::WifiCountry(code) => format!(
            "{} {}",
            say("WLAN-Land", "Wi-Fi country"),
            if code.is_empty() { "–" } else { code }
        ),
        Setting::Ssh(on) => format!(
            "SSH {}",
            if *on {
                say("an", "on")
            } else {
                say("aus", "off")
            }
        ),
        Setting::Session(id) => {
            format!(
                "{} {id}",
                say("Nach dem Einschalten:", "After switching on:")
            )
        }
        Setting::Autologin(user) if user.is_empty() => say(
            "Nach dem Einschalten wird nach dem Passwort gefragt",
            "Asks for the password after switching on",
        )
        .into(),
        Setting::Autologin(user) => format!(
            "{} {user}",
            say("Ohne Passwort angemeldet:", "Logged in without a password:")
        ),
        Setting::Boot(config) => boot(config),
        Setting::App(app) => format!(
            "{} {}",
            pideck_core::catalog::find(&app.id).map_or(app.id.as_str(), |a| a.name),
            if app.installed {
                say("installiert", "installed")
            } else {
                say("entfernt", "removed")
            }
        ),
        Setting::Programs(bundle) => format!(
            "{} {}",
            bundle.names.join(", "),
            if bundle.installed {
                say("installiert", "installed")
            } else {
                say("entfernt", "removed")
            }
        ),
        Setting::Share(share) => format!(
            "{} //{}/{} {}",
            say("Freigabe", "shared folder"),
            share.host,
            share.name,
            if share.connected {
                say("verbunden", "connected")
            } else {
                say("getrennt", "disconnected")
            }
        ),
        Setting::Packages(list) if list.is_empty() => {
            say("Ungenutzte Pakete entfernt", "unused packages removed").into()
        }
        Setting::Packages(list) => format!(
            "{} {}",
            list.len(),
            say("Systempakete aktualisiert", "system packages updated")
        ),
        Setting::Version(v) => format!("Pi-Deck {v}"),
    }
}

pub fn level(level: Level) -> &'static str {
    match level {
        Level::Off => say("aus", "off"),
        Level::Read => say("nur lesen", "looks only"),
        Level::Ask => say("fragt vor Änderungen", "asks before changes"),
        Level::Auto => say(
            "behebt Umkehrbares selbst",
            "fixes by itself what can be taken back",
        ),
    }
}

pub fn boot(config: &BootConfig) -> String {
    if config.is_stock() {
        return say("Standard", "Regular settings").into();
    }
    let mut parts = Vec::new();
    if let Some(mhz) = config.arm_mhz {
        parts.push(format!("CPU {mhz} MHz"));
    }
    if config.voltage_mv > 0 {
        parts.push(format!("+{} mV", config.voltage_mv));
    }
    if let Some(mhz) = config.gpu_mhz {
        parts.push(format!("GPU {mhz} MHz"));
    }
    if config.pcie_gen3 {
        parts.push("PCIe Gen 3".into());
    }
    if config.usb_full_current {
        parts.push(say("USB mit vollem Strom", "USB with full current").into());
    }
    if config.small_pages {
        parts.push(say("4K-Kernel", "4K kernel").into());
    }
    parts.join(", ")
}

pub fn verdict(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Passed => say("bestanden", "passed"),
        Verdict::Errors => say("Rechenfehler", "wrong results"),
        Verdict::Crashed => say("abgestürzt", "crashed"),
        Verdict::TooHot => say("zu heiß, gedrosselt", "too hot, slowed down"),
        Verdict::LowVoltage => say("Unterspannung", "voltage too low"),
        Verdict::Cancelled => say("abgebrochen", "stopped"),
    }
}

pub fn alert(alert: &Alert) -> String {
    let what = match alert.kind {
        AlertKind::Hot => say("Zu heiß", "Too hot"),
        AlertKind::UnderVoltage => say("Unterspannung", "Voltage too low"),
        AlertKind::Throttled => say("Gedrosselt", "Slowed down"),
    };
    match alert.temp_c {
        Some(temp) => format!("{what}, {} °C", decimal(temp, 0)),
        None => what.into(),
    }
}

/// Rough age of a point in time.
pub fn age(time: u64) -> String {
    let seconds = now_ms().saturating_sub(time) / 1000;
    let (count, de, en) = match seconds {
        0..60 => return say("gerade eben", "just now").into(),
        60..3600 => (seconds / 60, "Min.", "min"),
        3600..86400 => (seconds / 3600, "Std.", "h"),
        _ => (seconds / 86400, "Tg.", "d"),
    };
    if german() {
        format!("vor {count} {de}")
    } else {
        format!("{count} {en} ago")
    }
}
