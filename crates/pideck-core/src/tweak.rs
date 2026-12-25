//! Switches that make the system fit a handheld better. Each one is a small
//! file or a value of systemd, the list is fixed and all of them can be taken
//! back.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::services::{StartTime, Systemd};
use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tweak {
    /// The Wi-Fi does not doze off between packets, which costs streaming and
    /// SSH up to a tenth of a second.
    WifiAwake,
    /// Unused memory moves into the compressed swap earlier.
    GameMemory,
    /// Services in the background get less processor time than programs of
    /// the user when there is not enough for all.
    Foreground,
    /// The hardware restarts a deck that hangs.
    Watchdog,
    /// The setup of cloud servers does not run at every start.
    SkipCloudInit,
    /// The picture while the deck starts and switches off.
    BootLogo,
    /// Our theme for SDDM, which asks for the password after switching on or
    /// logging out.
    LoginScreen,
    /// Nothing holds up switching off for more than a few seconds.
    QuickStop,
    /// Messages of the system survive a restart, but never fill the disk.
    KeptLog,
    /// apt deletes the files of a package as soon as it is installed.
    LeanDownloads,
    /// The index of the manuals is built at night and not after every package.
    QuickInstalls,
    /// Plasma does not read all files for its search.
    NoIndexer,
    /// The firewall lets phones in while files are exchanged. Only there with
    /// a firewall that is switched on.
    PhoneDoor,
    /// The clock is set from the internet.
    InternetTime,
}

impl Tweak {
    pub const ALL: [Self; 14] = [
        Self::WifiAwake,
        Self::GameMemory,
        Self::Foreground,
        Self::Watchdog,
        Self::SkipCloudInit,
        Self::BootLogo,
        Self::LoginScreen,
        Self::QuickStop,
        Self::KeptLog,
        Self::LeanDownloads,
        Self::QuickInstalls,
        Self::NoIndexer,
        Self::PhoneDoor,
        Self::InternetTime,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::WifiAwake => "wifi-awake",
            Self::GameMemory => "game-memory",
            Self::Foreground => "foreground",
            Self::Watchdog => "watchdog",
            Self::SkipCloudInit => "skip-cloud-init",
            Self::BootLogo => "boot-logo",
            Self::LoginScreen => "login-screen",
            Self::QuickStop => "quick-stop",
            Self::KeptLog => "kept-log",
            Self::LeanDownloads => "lean-downloads",
            Self::QuickInstalls => "quick-installs",
            Self::NoIndexer => "no-indexer",
            Self::PhoneDoor => "phone-door",
            Self::InternetTime => "internet-time",
        }
    }

    pub fn parse(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.name() == name)
            .ok_or_else(|| Error::invalid(format!("there is no switch called {name}")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakState {
    pub id: Tweak,
    pub on: bool,
}

/// A switch as it stands on this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: Tweak,
    pub on: bool,
    /// What it is about exists here.
    pub possible: bool,
    /// Still being set up, the deck should not lose its power now.
    #[serde(default)]
    pub busy: bool,
}

/// Everything the page about optimisations shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Overview {
    pub tweaks: Vec<Offer>,
    /// Dispensable services that are installed.
    pub services: Vec<StartTime>,
    /// Settings of the bootloader. Pi-Deck only reads them.
    pub bootloader: BTreeMap<String, String>,
}

pub trait Tweaks: Send + Sync {
    fn state(&self, id: Tweak) -> Offer;
    fn set(&self, id: Tweak, on: bool) -> Result<()>;
    fn overview(&self) -> Overview;
    fn bootloader(&self) -> BTreeMap<String, String>;
    /// Places the switches write to, but cannot.
    fn closed(&self) -> Vec<String>;
}

const WIFI: &str = "etc/NetworkManager/conf.d/90-pideck-wifi.conf";
const MEMORY: &str = "etc/sysctl.d/90-pideck-memory.conf";
const WATCHDOG: &str = "etc/systemd/system.conf.d/90-pideck-watchdog.conf";
const NO_CLOUD: &str = "etc/cloud/cloud-init.disabled";

/// The name puts it after everything a desktop writes there.
const LOGIN: &str = "etc/sddm.conf.d/zz-pideck-theme.conf";
const LOGIN_THEME: &str = "usr/share/sddm/themes/pideck/Main.qml";

/// For services of the system and for those of the user.
const STOP: [&str; 2] = [
    "etc/systemd/system.conf.d/90-pideck-stop.conf",
    "etc/systemd/user.conf.d/90-pideck-stop.conf",
];
const LOG: &str = "etc/systemd/journald.conf.d/90-pideck-log.conf";
const DOWNLOADS: &str = "etc/apt/apt.conf.d/90pideck-downloads";
/// The trigger of man-db looks for this file. The note says that it was us,
/// so that it comes back when Pi-Deck is removed.
const MANUALS: &str = "var/lib/man-db/auto-update";
const MANUALS_NOTE: &str = "var/lib/pideck/manuals-at-night";
const INDEXER: &str = "etc/xdg/baloofilerc";
const INDEXER_START: &str = "etc/xdg/autostart/baloo_file.desktop";

/// Where the exchange with a phone listens, see `exchange.cpp`.
/// For the exchange of files and the page for other devices.
const DOORS: &str = "8475-8476/tcp";
const DOORS_UFW: &str = "8475:8476/tcp";
/// All there was until 1.1.
const OLD_DOOR: &str = "8475/tcp";
const UFW: &str = "etc/ufw/ufw.conf";
const UFW_RULES: &str = "etc/ufw/user.rules";

const THEMES: &str = "usr/share/plymouth/themes";
const OLD_THEME: &str = "var/lib/pideck/splash-before";
const SPLASH_UNIT: &str = "pideck-splash.service";

/// Reading back from compressed memory is quick and needs no reading ahead.
const VALUES: [(&str, &str); 4] = [
    ("swappiness", "150"),
    ("page-cluster", "0"),
    ("watermark_boost_factor", "0"),
    ("watermark_scale_factor", "125"),
];
/// Compared to 100 for the programs of the user.
const BACKGROUND_WEIGHT: &str = "30";

/// Runs a program and returns what it says. Tests have their own.
type Run = Box<dyn Fn(&[&str]) -> Option<String> + Send + Sync>;

pub struct System {
    root: PathBuf,
    run: Run,
}

impl Default for System {
    fn default() -> Self {
        Self {
            root: "/".into(),
            run: Box::new(run),
        }
    }
}

fn run(command: &[&str]) -> Option<String> {
    let (program, arguments) = command.split_first()?;
    let output = Command::new(program)
        .env("LC_ALL", "C")
        .env_remove("NOTIFY_SOCKET")
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Those that can be told what to let in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Firewall {
    Firewalld,
    Ufw,
}

impl System {
    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join(path)).ok()
    }

    fn write(&self, path: &str, text: &str) -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let path = self.root.join(path);
        let failed = |e: std::io::Error| Error::Failed(format!("{}: {e}", path.display()));
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory).map_err(failed)?;
        }
        std::fs::write(&path, text).map_err(failed)?;
        // The daemon keeps its own files to itself, but these are for others.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).map_err(failed)
    }

    fn remove(&self, path: &str) -> Result<()> {
        let path = self.root.join(path);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(Error::Failed(format!("{}: {e}", path.display())))
            }
            _ => Ok(()),
        }
    }

    fn order(&self, command: &[&str]) -> Result<()> {
        match (self.run)(command) {
            Some(_) => Ok(()),
            None => Err(Error::Failed(format!("{} did not work", command[0]))),
        }
    }

    fn wifi_devices(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.root.join("sys/class/net")) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|e| e.path().join("phy80211").exists())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn set_wifi(&self, awake: bool) -> Result<()> {
        if awake {
            self.write(
                WIFI,
                "# Written by Pi-Deck. 2 switches the power saving of the Wi-Fi off.\n\
                 [connection]\nwifi.powersave=2\n",
            )?;
        } else {
            self.remove(WIFI)?;
        }
        // Counts for the next connection, the present one is told directly.
        let _ = (self.run)(&["nmcli", "general", "reload", "conf"]);
        for device in self.wifi_devices() {
            let state = if awake { "off" } else { "on" };
            if (self.run)(&["iw", "dev", &device, "set", "power_save", state]).is_none() {
                tracing::info!("{device} follows with its next connection");
            }
        }
        Ok(())
    }

    fn set_memory(&self, on: bool) -> Result<()> {
        let value = |key: &str| format!("proc/sys/vm/{key}");
        if on {
            // The values from before go along, so that switching off brings
            // them back without a restart.
            let mut text = String::from("# Written by Pi-Deck for swap in compressed memory.\n");
            for (key, _) in VALUES {
                if let Some(old) = self.read(&value(key)) {
                    text += &format!("# before: {key}={}\n", old.trim());
                }
            }
            for (key, new) in VALUES {
                text += &format!("vm.{key}={new}\n");
            }
            self.write(MEMORY, &text)?;
        }
        let file = self.read(MEMORY).unwrap_or_default();
        let wanted: Vec<(String, String)> = if on {
            VALUES.map(|(k, v)| (k.into(), v.into())).to_vec()
        } else {
            file.lines()
                .filter_map(|l| l.strip_prefix("# before: ")?.split_once('='))
                .filter(|(key, old)| {
                    VALUES.iter().any(|(k, _)| k == key) && old.parse::<u32>().is_ok()
                })
                .map(|(k, v)| (k.into(), v.into()))
                .collect()
        };
        if !on {
            self.remove(MEMORY)?;
        }
        for (key, new) in wanted {
            if let Err(e) = std::fs::write(self.root.join(value(&key)), &new) {
                tracing::warn!("vm.{key} only changes with the next start: {e}");
            }
        }
        Ok(())
    }

    fn set_watchdog(&self, on: bool) -> Result<()> {
        // Always says it, because the system may have an opinion of its own.
        let value = if on { "15s" } else { "0" };
        self.write(
            WATCHDOG,
            &format!("# Written by Pi-Deck.\n[Manager]\nRuntimeWatchdogSec={value}\n"),
        )?;
        self.order(&["systemctl", "daemon-reexec"])
    }

    fn theme(&self) -> String {
        (self.run)(&["plymouth-set-default-theme"])
            .map(|text| text.trim().to_owned())
            .unwrap_or_default()
    }

    /// The picture is part of the files the kernel starts with. Building them
    /// takes a while, so that goes on in the background.
    fn set_boot_logo(&self, on: bool) -> Result<()> {
        if self.splash_busy() {
            return Err(Error::Failed(
                "the start screen is still being set up, that takes about a minute".into(),
            ));
        }
        let plain = |name: &str| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
                && self.root.join(THEMES).join(name).is_dir()
        };
        let theme = if on {
            let old = self.theme();
            if old != "pideck" && plain(&old) {
                self.write(OLD_THEME, &old)?;
            }
            "pideck".to_owned()
        } else {
            // The one of Raspberry Pi OS if nobody knows better.
            let old = self.read(OLD_THEME).unwrap_or_default();
            [old.trim(), "pix", "spinner", "text"]
                .into_iter()
                .find(|name| plain(name))
                .ok_or_else(|| Error::NotFound("no other start screen".into()))?
                .to_owned()
        };
        // Both write to places that are closed to the daemon.
        self.order(&[
            "systemd-run",
            "--quiet",
            "--wait",
            "--collect",
            "plymouth-set-default-theme",
            &theme,
        ])?;
        let unit = format!("--unit={SPLASH_UNIT}");
        self.order(&[
            "systemd-run",
            "--quiet",
            "--collect",
            &unit,
            "--property=Nice=5",
            "update-initramfs",
            "-u",
            "-k",
            "all",
        ])
    }

    /// Nothing is replaced: without our file, the theme from before counts.
    fn set_login_screen(&self, on: bool) -> Result<()> {
        if !on {
            return self.remove(LOGIN);
        }
        // SDDM reads this one last.
        let mut own = crate::host::Ini::new();
        let text = self.read("etc/sddm.conf").unwrap_or_default();
        crate::host::read_ini(&text, &mut own);
        let fixed = own.get(&("Theme".into(), "Current".into()));
        if fixed.is_some_and(|theme| !theme.is_empty() && theme != "pideck") {
            return Err(Error::Failed(
                "/etc/sddm.conf has a theme of its own, remove it there".into(),
            ));
        }
        self.write(
            LOGIN,
            "# Written by Pi-Deck. Delete it for the login screen from before.\n\
             [Theme]\nCurrent=pideck\n",
        )
    }

    fn set_quick_stop(&self, on: bool) -> Result<()> {
        for file in STOP {
            if on {
                self.write(
                    file,
                    "# Written by Pi-Deck. Debian waits for 90 seconds.\n\
                     [Manager]\nDefaultTimeoutStopSec=12s\n",
                )?;
            } else {
                self.remove(file)?;
            }
        }
        self.order(&["systemctl", "daemon-reload"])
    }

    fn set_kept_log(&self, on: bool) -> Result<()> {
        if on {
            self.write(
                LOG,
                "# Written by Pi-Deck. Raspberry Pi OS forgets everything at a restart.\n\
                 [Journal]\nStorage=persistent\nSystemMaxUse=100M\n",
            )?;
        } else {
            self.remove(LOG)?;
        }
        self.order(&["systemctl", "restart", "systemd-journald.service"])?;
        // Takes over what is only in memory so far.
        if on && (self.run)(&["systemctl", "restart", "systemd-journal-flush.service"]).is_none() {
            tracing::info!("the messages so far stay in memory");
        }
        Ok(())
    }

    fn set_quick_installs(&self, on: bool) -> Result<()> {
        if on {
            self.write(MANUALS_NOTE, "")?;
            self.remove(MANUALS)
        } else {
            self.write(MANUALS, "")?;
            self.remove(MANUALS_NOTE)
        }
    }

    fn firewall(&self) -> Option<Firewall> {
        if self.property(Some("firewalld.service"), "ActiveState") == "active" {
            return Some(Firewall::Firewalld);
        }
        let ufw = self.read(UFW)?;
        ufw.lines()
            .any(|l| l.trim().eq_ignore_ascii_case("enabled=yes"))
            .then_some(Firewall::Ufw)
    }

    fn door_open(&self, firewall: Firewall) -> bool {
        match firewall {
            Firewall::Firewalld => {
                let query = format!("--query-port={DOORS}");
                (self.run)(&["firewall-cmd", "--quiet", &query]).is_some()
            }
            Firewall::Ufw => self.read(UFW_RULES).is_some_and(|rules| {
                rules
                    .lines()
                    .any(|l| l.starts_with("### tuple ### allow tcp 8475:8476 "))
            }),
        }
    }

    /// Now and after the next start.
    fn set_door(&self, open: bool) -> Result<()> {
        match self.firewall() {
            Some(Firewall::Firewalld) => {
                let verb = if open { "add" } else { "remove" };
                let change = format!("--{verb}-port={DOORS}");
                let old = format!("--remove-port={OLD_DOOR}");
                for place in [&["--permanent"][..], &[]] {
                    let mut command = vec!["firewall-cmd", "--quiet"];
                    command.extend(place);
                    let mut forget = command.clone();
                    forget.push(&old);
                    // Usually it is not there.
                    let _ = self.order(&forget);
                    command.push(&change);
                    self.order(&command)?;
                }
                Ok(())
            }
            Some(Firewall::Ufw) => {
                // Writes to places that are closed to the daemon.
                let ufw = |words: &[&str]| {
                    let mut command = vec!["systemd-run", "--quiet", "--wait", "--collect", "ufw"];
                    command.extend(words);
                    self.order(&command)
                };
                if self.read(UFW_RULES).is_some_and(|rules| {
                    rules
                        .lines()
                        .any(|l| l.starts_with("### tuple ### allow tcp 8475 "))
                }) {
                    ufw(&["delete", "allow", OLD_DOOR])?;
                }
                if open {
                    ufw(&["allow", DOORS_UFW])
                } else {
                    ufw(&["delete", "allow", DOORS_UFW])
                }
            }
            None => Err(Error::NotFound("there is no firewall".into())),
        }
    }

    fn splash_busy(&self) -> bool {
        matches!(
            self.property(Some(SPLASH_UNIT), "ActiveState").as_str(),
            "active" | "activating"
        )
    }

    fn property(&self, unit: Option<&str>, name: &str) -> String {
        let property = format!("--property={name}");
        let mut command = vec!["systemctl", "show", "--value", &property];
        command.extend(unit);
        (self.run)(&command)
            .map(|text| text.trim().to_owned())
            .unwrap_or_default()
    }

    fn ask_bootloader(&self) -> BTreeMap<String, String> {
        let mut found: BTreeMap<_, _> = (self.run)(&["vcgencmd", "bootloader_config"])
            .map(|text| parse_bootloader(&text))
            .unwrap_or_default();
        if found.is_empty() {
            return found;
        }
        // The first line is the day it was built.
        if let Some(version) = (self.run)(&["vcgencmd", "bootloader_version"])
            .and_then(|text| text.lines().next().map(|l| l.trim().to_owned()))
        {
            found.insert("version".into(), version);
        }
        found
    }
}

/// Only what the interface has something to say about.
fn parse_bootloader(text: &str) -> BTreeMap<String, String> {
    const KNOWN: [&str; 4] = [
        "POWER_OFF_ON_HALT",
        "WAKE_ON_GPIO",
        "PSU_MAX_CURRENT",
        "BOOT_ORDER",
    ];
    let mut found = BTreeMap::new();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        if KNOWN.contains(&key) && value.len() < 32 {
            found.insert(key.into(), value.trim().into());
        }
    }
    // Something was said, so what is missing has its usual value.
    if text.contains("[all]") || !found.is_empty() {
        found
            .entry("POWER_OFF_ON_HALT".into())
            .or_insert_with(|| "0".into());
    }
    found
}

impl Tweaks for System {
    fn state(&self, id: Tweak) -> Offer {
        let there = |path: &str| self.root.join(path).exists();
        let (on, possible) = match id {
            Tweak::WifiAwake => (there(WIFI), !self.wifi_devices().is_empty()),
            Tweak::GameMemory => (
                there(MEMORY),
                self.read("proc/swaps").is_some_and(|s| s.contains("zram")),
            ),
            Tweak::Foreground => (
                self.property(Some("system.slice"), "CPUWeight") == BACKGROUND_WEIGHT,
                there("sys/fs/cgroup/cgroup.controllers"),
            ),
            Tweak::Watchdog => (
                !matches!(
                    self.property(None, "RuntimeWatchdogUSec").as_str(),
                    "" | "0" | "infinity"
                ),
                there("dev/watchdog0"),
            ),
            Tweak::SkipCloudInit => (there(NO_CLOUD), there("usr/bin/cloud-init")),
            Tweak::BootLogo => {
                let possible = there("usr/sbin/plymouth-set-default-theme")
                    && there("usr/share/plymouth/themes/pideck/pideck.plymouth")
                    && self
                        .read("proc/cmdline")
                        .is_some_and(|line| line.split_whitespace().any(|w| w == "splash"));
                (possible && self.theme() == "pideck", possible)
            }
            Tweak::LoginScreen => {
                // The theme needs the greeter of SDDM for Qt 6.
                let sddm = std::fs::read_link(
                    self.root.join("etc/systemd/system/display-manager.service"),
                )
                .is_ok_and(|to| to.ends_with("sddm.service"));
                let possible = sddm && there("usr/bin/sddm-greeter-qt6") && there(LOGIN_THEME);
                (there(LOGIN), possible)
            }
            Tweak::QuickStop => (there(STOP[0]), there("run/systemd/system")),
            Tweak::KeptLog => (there(LOG), there("run/systemd/journal")),
            Tweak::LeanDownloads => (there(DOWNLOADS), there("etc/apt/apt.conf.d")),
            Tweak::QuickInstalls => {
                let possible = there("usr/bin/mandb") && there("var/lib/man-db");
                (possible && !there(MANUALS), possible)
            }
            Tweak::NoIndexer => {
                let own = self
                    .read(INDEXER)
                    .is_none_or(|text| text.contains("Written by Pi-Deck"));
                (there(INDEXER) && own, there(INDEXER_START) && own)
            }
            Tweak::PhoneDoor => {
                let firewall = self.firewall();
                (
                    firewall.is_some_and(|f| self.door_open(f)),
                    firewall.is_some(),
                )
            }
            Tweak::InternetTime => {
                let text =
                    (self.run)(&["timedatectl", "show", "--property=NTP", "--property=CanNTP"])
                        .unwrap_or_default();
                let yes = |key: &str| {
                    text.lines()
                        .any(|l| l.strip_prefix(key).is_some_and(|v| v == "=yes"))
                };
                (yes("NTP"), yes("CanNTP"))
            }
        };
        let busy = id == Tweak::BootLogo && possible && self.splash_busy();
        Offer {
            id,
            on,
            possible,
            busy,
        }
    }

    fn set(&self, id: Tweak, on: bool) -> Result<()> {
        match id {
            Tweak::WifiAwake => self.set_wifi(on),
            Tweak::GameMemory => self.set_memory(on),
            Tweak::Foreground => {
                let weight = format!("CPUWeight={}", if on { BACKGROUND_WEIGHT } else { "" });
                self.order(&["systemctl", "set-property", "system.slice", &weight])
            }
            Tweak::Watchdog => self.set_watchdog(on),
            Tweak::SkipCloudInit if on => self.write(
                NO_CLOUD,
                "Written by Pi-Deck, delete it to run cloud-init.\n",
            ),
            Tweak::SkipCloudInit => self.remove(NO_CLOUD),
            Tweak::BootLogo => self.set_boot_logo(on),
            Tweak::LoginScreen => self.set_login_screen(on),
            Tweak::QuickStop => self.set_quick_stop(on),
            Tweak::KeptLog => self.set_kept_log(on),
            Tweak::LeanDownloads if on => self.write(
                DOWNLOADS,
                "// Written by Pi-Deck.\nAPT::Keep-Downloaded-Packages \"false\";\n",
            ),
            Tweak::LeanDownloads => self.remove(DOWNLOADS),
            Tweak::QuickInstalls => self.set_quick_installs(on),
            // Counts from the next login on.
            Tweak::NoIndexer if on => self.write(
                INDEXER,
                "# Written by Pi-Deck.\n[Basic Settings]\nIndexing-Enabled=false\n",
            ),
            Tweak::NoIndexer => self.remove(INDEXER),
            Tweak::PhoneDoor => self.set_door(on),
            Tweak::InternetTime => {
                self.order(&["timedatectl", "set-ntp", if on { "true" } else { "false" }])
            }
        }
    }

    fn overview(&self) -> Overview {
        Overview {
            tweaks: Tweak::ALL.map(|t| self.state(t)).to_vec(),
            services: Systemd.optional(),
            bootloader: self.bootloader(),
        }
    }

    fn bootloader(&self) -> BTreeMap<String, String> {
        self.ask_bootloader()
    }

    fn closed(&self) -> Vec<String> {
        let files = [
            WIFI, MEMORY, WATCHDOG, NO_CLOUD, LOGIN, LOG, DOWNLOADS, MANUALS, INDEXER,
        ];
        let mut closed: Vec<String> = files
            .iter()
            .chain(&STOP)
            .filter_map(|file| {
                let directory = self.root.join(file).parent()?.to_path_buf();
                // Belongs to something that is not installed.
                if !directory.is_dir() {
                    return None;
                }
                let probe = directory.join(".pideck-probe");
                let open = std::fs::write(&probe, "").is_ok();
                let _ = std::fs::remove_file(probe);
                (!open).then(|| directory.display().to_string())
            })
            .collect();
        closed.sort_unstable();
        closed.dedup();
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Calls = Arc<Mutex<Vec<String>>>;

    fn system() -> (tempfile::TempDir, System, Calls) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in [
            ("proc/sys/vm/swappiness", "60\n"),
            ("proc/sys/vm/page-cluster", "3\n"),
            ("proc/sys/vm/watermark_boost_factor", "15000\n"),
            ("proc/sys/vm/watermark_scale_factor", "10\n"),
            (
                "proc/swaps",
                "Filename\n/dev/zram0 partition 2097136 0 100\n",
            ),
            ("sys/class/net/wlan0/phy80211/name", "phy0\n"),
            ("sys/class/net/eth0/speed", "1000\n"),
        ] {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let calls = Calls::default();
        let log = calls.clone();
        let system = System {
            root: dir.path().into(),
            run: Box::new(move |command| {
                log.lock().unwrap().push(command.join(" "));
                match command {
                    [.., "--property=CPUWeight", "system.slice"] => Some("30\n".into()),
                    [.., "--property=RuntimeWatchdogUSec"] => Some("infinity\n".into()),
                    ["plymouth-set-default-theme"] => Some("pix\n".into()),
                    ["vcgencmd", "bootloader_config"] => {
                        Some("[all]\nBOOT_UART=1\nBOOT_ORDER=0xf416\nPOWER_OFF_ON_HALT=0\n".into())
                    }
                    ["vcgencmd", "bootloader_version"] => {
                        Some("2026/05/08 15:13:17\nversion 1234\n".into())
                    }
                    _ => Some(String::new()),
                }
            }),
        };
        (dir, system, calls)
    }

    #[test]
    fn names_lead_back_to_the_switch() {
        for tweak in Tweak::ALL {
            assert_eq!(Tweak::parse(tweak.name()).unwrap(), tweak);
            let json = serde_json::to_string(&tweak).unwrap();
            assert_eq!(json, format!("\"{}\"", tweak.name()));
        }
        assert!(Tweak::parse("../etc").is_err());
    }

    #[test]
    fn the_wifi_stays_awake() {
        let (dir, system, calls) = system();
        assert!(system.state(Tweak::WifiAwake).possible);
        system.set(Tweak::WifiAwake, true).unwrap();
        assert!(system.state(Tweak::WifiAwake).on);
        let text = std::fs::read_to_string(dir.path().join(WIFI)).unwrap();
        assert!(text.ends_with("[connection]\nwifi.powersave=2\n"));
        // Only the adapter with an antenna.
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "nmcli general reload conf",
                "iw dev wlan0 set power_save off"
            ]
        );
        system.set(Tweak::WifiAwake, false).unwrap();
        assert!(!system.state(Tweak::WifiAwake).on);
        system.set(Tweak::WifiAwake, false).unwrap();
    }

    #[test]
    fn memory_gets_its_old_values_back() {
        let (dir, system, _) = system();
        let now =
            |key: &str| std::fs::read_to_string(dir.path().join("proc/sys/vm").join(key)).unwrap();
        system.set(Tweak::GameMemory, true).unwrap();
        assert_eq!(now("swappiness"), "150");
        assert_eq!(now("page-cluster"), "0");
        assert!(system.state(Tweak::GameMemory).on);
        system.set(Tweak::GameMemory, false).unwrap();
        assert_eq!(now("swappiness"), "60");
        assert_eq!(now("watermark_boost_factor"), "15000");
        assert!(!dir.path().join(MEMORY).exists());

        // Without compressed swap it would do harm.
        std::fs::write(dir.path().join("proc/swaps"), "/dev/nvme0n1p3 partition").unwrap();
        assert!(!system.state(Tweak::GameMemory).possible);
    }

    #[test]
    fn systemd_does_the_rest() {
        let (dir, system, calls) = system();
        system.set(Tweak::Foreground, true).unwrap();
        system.set(Tweak::Foreground, false).unwrap();
        system.set(Tweak::Watchdog, true).unwrap();
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "systemctl set-property system.slice CPUWeight=30",
                "systemctl set-property system.slice CPUWeight=",
                "systemctl daemon-reexec",
            ]
        );
        let text = std::fs::read_to_string(dir.path().join(WATCHDOG)).unwrap();
        assert!(text.ends_with("RuntimeWatchdogSec=15s\n"));
        assert!(system.state(Tweak::Foreground).on);
        assert!(!system.state(Tweak::Watchdog).on);
        assert!(!system.state(Tweak::Watchdog).possible);
        system.set(Tweak::SkipCloudInit, true).unwrap();
        assert!(system.state(Tweak::SkipCloudInit).on);
        system.set(Tweak::SkipCloudInit, false).unwrap();
        assert!(!dir.path().join(NO_CLOUD).exists());
    }

    #[test]
    fn the_start_screen_comes_and_goes() {
        let (dir, system, calls) = system();
        assert!(!system.state(Tweak::BootLogo).possible);
        for name in ["pideck", "pix"] {
            std::fs::create_dir_all(dir.path().join(THEMES).join(name)).unwrap();
        }
        system.set(Tweak::BootLogo, true).unwrap();
        // The stand-in says `pix` when somebody asks for the present one.
        assert_eq!(system.read(OLD_THEME).unwrap(), "pix");
        system.set(Tweak::BootLogo, false).unwrap();
        let calls = calls.lock().unwrap().join("\n");
        assert!(calls.contains("--wait --collect plymouth-set-default-theme pideck\n"));
        assert!(calls.contains("--wait --collect plymouth-set-default-theme pix\n"));
        assert_eq!(calls.matches("update-initramfs -u -k all").count(), 2);
    }

    #[test]
    fn the_login_screen_can_always_be_taken_back() {
        let (dir, system, _) = system();
        assert!(!system.state(Tweak::LoginScreen).possible);
        for path in [LOGIN_THEME, "usr/bin/sddm-greeter-qt6"] {
            system.write(path, "").unwrap();
        }
        let link = dir
            .path()
            .join("etc/systemd/system/display-manager.service");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink("/usr/lib/systemd/system/sddm.service", link).unwrap();
        assert!(system.state(Tweak::LoginScreen).possible);
        system.set(Tweak::LoginScreen, true).unwrap();
        assert!(system.state(Tweak::LoginScreen).on);
        assert!(
            system
                .read(LOGIN)
                .unwrap()
                .ends_with("[Theme]\nCurrent=pideck\n")
        );
        system.set(Tweak::LoginScreen, false).unwrap();
        assert!(!dir.path().join(LOGIN).exists());

        // What the user has written there by hand counts more than ours.
        system
            .write("etc/sddm.conf", "[Theme]\nCurrent=maui\n")
            .unwrap();
        assert!(system.set(Tweak::LoginScreen, true).is_err());
        assert!(!system.state(Tweak::LoginScreen).on);
    }

    #[test]
    fn small_files_come_and_go() {
        let (dir, system, calls) = system();
        for path in [
            "run/systemd/system/x",
            "run/systemd/journal/x",
            "etc/apt/apt.conf.d/01autoremove",
            "usr/bin/mandb",
            MANUALS,
            INDEXER_START,
        ] {
            system.write(path, "").unwrap();
        }
        let before = calls.lock().unwrap().len();
        for (tweak, file, text) in [
            (Tweak::QuickStop, STOP[1], "DefaultTimeoutStopSec=12s\n"),
            (Tweak::KeptLog, LOG, "SystemMaxUse=100M\n"),
            (Tweak::LeanDownloads, DOWNLOADS, "-Packages \"false\";\n"),
            (Tweak::NoIndexer, INDEXER, "Indexing-Enabled=false\n"),
        ] {
            let state = system.state(tweak);
            assert!(state.possible && !state.on, "{}", tweak.name());
            system.set(tweak, true).unwrap();
            assert!(system.state(tweak).on);
            assert!(system.read(file).unwrap().ends_with(text));
            system.set(tweak, false).unwrap();
            assert!(!system.state(tweak).on);
            assert!(!dir.path().join(file).exists());
        }
        let calls = calls.lock().unwrap()[before..].join("\n");
        assert_eq!(calls.matches("systemctl daemon-reload").count(), 2);
        assert_eq!(calls.matches("restart systemd-journald.service").count(), 2);

        assert!(!system.state(Tweak::QuickInstalls).on);
        system.set(Tweak::QuickInstalls, true).unwrap();
        assert!(system.state(Tweak::QuickInstalls).on);
        assert!(dir.path().join(MANUALS_NOTE).exists());
        system.set(Tweak::QuickInstalls, false).unwrap();
        assert!(dir.path().join(MANUALS).exists());
        assert!(!dir.path().join(MANUALS_NOTE).exists());

        assert!(system.closed().is_empty());
        assert!(!dir.path().join("etc/xdg/.pideck-probe").exists());

        // The file of somebody else is left alone.
        system.write(INDEXER, "[Basic Settings]\n").unwrap();
        assert!(!system.state(Tweak::NoIndexer).possible);
    }

    #[test]
    fn reads_the_bootloader() {
        let (_dir, system, _) = system();
        let found = system.bootloader();
        assert_eq!(found["BOOT_ORDER"], "0xf416");
        assert_eq!(found["POWER_OFF_ON_HALT"], "0");
        assert_eq!(found["version"], "2026/05/08 15:13:17");
        assert!(!found.contains_key("BOOT_UART"));
        assert_eq!(
            parse_bootloader("[all]\nBOOT_UART=0\n")["POWER_OFF_ON_HALT"],
            "0"
        );
        assert!(parse_bootloader("").is_empty());
    }

    #[test]
    fn opens_the_firewall_for_a_phone() {
        let (dir, system, calls) = system();
        let last = || calls.lock().unwrap().last().unwrap().clone();
        assert!(!system.state(Tweak::PhoneDoor).possible, "no firewall");
        assert!(system.set(Tweak::PhoneDoor, true).is_err());

        std::fs::create_dir_all(dir.path().join("etc/ufw")).unwrap();
        let ufw = dir.path().join("etc/ufw/ufw.conf");
        std::fs::write(&ufw, "# comment\nENABLED=no\n").unwrap();
        assert!(!system.state(Tweak::PhoneDoor).possible, "switched off");
        std::fs::write(&ufw, "ENABLED=yes\nLOGLEVEL=low\n").unwrap();
        let offer = system.state(Tweak::PhoneDoor);
        assert!(offer.possible && !offer.on);
        system.set(Tweak::PhoneDoor, true).unwrap();
        assert!(last().ends_with(" ufw allow 8475:8476/tcp"));
        let rule = "### tuple ### allow tcp 8475:8476 0.0.0.0/0 any 0.0.0.0/0 in\n";
        std::fs::write(dir.path().join(UFW_RULES), rule).unwrap();
        assert!(system.state(Tweak::PhoneDoor).on);
        system.set(Tweak::PhoneDoor, false).unwrap();
        assert!(last().ends_with(" ufw delete allow 8475:8476/tcp"));
        // The narrow one from before does not stay behind.
        let old = "### tuple ### allow tcp 8475 0.0.0.0/0 any 0.0.0.0/0 in\n";
        std::fs::write(dir.path().join(UFW_RULES), old).unwrap();
        assert!(!system.state(Tweak::PhoneDoor).on);
        system.set(Tweak::PhoneDoor, true).unwrap();
        let count = calls.lock().unwrap().len();
        assert!(calls.lock().unwrap()[count - 2].ends_with(" ufw delete allow 8475/tcp"));

        let log = calls.clone();
        let firewalld = System {
            root: dir.path().into(),
            run: Box::new(move |command| {
                log.lock().unwrap().push(command.join(" "));
                match command {
                    [.., "firewalld.service"] => Some("active\n".into()),
                    ["firewall-cmd", _, query] if query.starts_with("--query") => None,
                    _ => Some(String::new()),
                }
            }),
        };
        let offer = firewalld.state(Tweak::PhoneDoor);
        assert!(offer.possible && !offer.on);
        firewalld.set(Tweak::PhoneDoor, true).unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(
            calls[calls.len() - 4..],
            [
                "firewall-cmd --quiet --permanent --remove-port=8475/tcp",
                "firewall-cmd --quiet --permanent --add-port=8475-8476/tcp",
                "firewall-cmd --quiet --remove-port=8475/tcp",
                "firewall-cmd --quiet --add-port=8475-8476/tcp",
            ]
        );
    }
}
