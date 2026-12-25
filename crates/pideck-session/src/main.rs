//! Turns Pi-Deck into the whole user interface.
//!
//! `pideck-session` is what the login screen starts. It runs the compositor
//! labwc, which in turn runs `pideck-session inside` with the interface. The
//! interface keeps `pideck-session helper` at its side for everything that is
//! about other windows.

mod agent;
mod bar;
mod card;
mod clips;
mod dress;
mod gamepad;
mod glance;
mod handle;
mod helper;
mod input;
mod keyboard;
mod keys;
mod levels;
mod link;
mod notices;
mod outputs;
mod pad;
mod paint;
mod power;
mod range;
mod remote;
mod screen;
mod server;
mod spaces;

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

const CONFIG: &str = "/usr/share/pideck/session";
/// A program that ends this quickly this often will not get better.
const BRIEF: Duration = Duration::from_secs(20);
const ATTEMPTS: u32 = 4;
/// The interface wants to be started again, for example after an update.
const AGAIN: i32 = 75;

fn main() -> ExitCode {
    let task = std::env::args().nth(1);
    let result = match task.as_deref() {
        None => start(),
        Some("inside") => inside(),
        Some("helper") => helper::run(),
        Some("remote") => remote::run(),
        Some("greeter") => greeter(),
        Some("home") => call("Home"),
        Some("power") => power::pressed(),
        Some("key") => key(),
        Some("--version") => {
            println!("pideck-session {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(other) => Err(anyhow::anyhow!("unknown task: {other}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pideck-session: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Where our rules for the compositor lie.
fn config_dir() -> PathBuf {
    std::env::var_os("PIDECK_SESSION_CONFIG").map_or_else(|| PathBuf::from(CONFIG), PathBuf::from)
}

/// Replaces itself with the compositor.
fn start() -> Result<()> {
    let input = input::stored();
    let config = input::prepare(&config_dir(), &input).unwrap_or_else(|e| {
        eprintln!("pideck-session: only the usual settings: {e:#}");
        config_dir()
    });
    if let Err(e) = range::prepare() {
        eprintln!("pideck-session: the screen keeps its levels: {e:#}");
    }
    let this = std::env::current_exe().context("own path")?;
    let mut labwc = Command::new("labwc");
    labwc
        .arg("--config-dir")
        .arg(config)
        .arg("--startup")
        .arg(format!("{} inside", this.display()))
        .env("XDG_CURRENT_DESKTOP", "PiDeck:wlroots")
        .env("XDG_SESSION_DESKTOP", "pideck")
        .env("XDG_SESSION_TYPE", "wayland")
        // Firefox and Electron still have to be asked.
        .env("MOZ_ENABLE_WAYLAND", "1")
        .env("ELECTRON_OZONE_PLATFORM_HINT", "auto");
    for (key, value) in input.keyboard() {
        labwc.env(key, value);
    }
    // Settings for programs that have none of their own, see `dress.rs`.
    if let Some(own) = dress::directory() {
        let dirs = std::env::var("XDG_CONFIG_DIRS")
            .ok()
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| "/etc/xdg".into());
        labwc.env("XDG_CONFIG_DIRS", format!("{}:{dirs}", own.display()));
    }
    match dress::menu_prefix() {
        Some(prefix) => labwc.env("XDG_MENU_PREFIX", prefix),
        None => labwc.env_remove("XDG_MENU_PREFIX"),
    };
    // Programs of KDE look like they do on the desktop.
    let plugins = ["aarch64-linux-gnu", "x86_64-linux-gnu"]
        .map(|triple| format!("/usr/lib/{triple}/qt6/plugins/platformthemes"));
    if std::env::var_os("QT_QPA_PLATFORMTHEME").is_none()
        && plugins
            .iter()
            .any(|dir| Path::new(dir).join("KDEPlasmaPlatformTheme6.so").exists())
    {
        labwc.env("QT_QPA_PLATFORMTHEME", "kde");
    }
    bail!("labwc: {}", labwc.exec())
}

/// The ground of the login screen, for a deck without a desktop. SDDM starts
/// this as a user of its own and puts its screen on top.
fn greeter() -> Result<()> {
    let mut labwc = Command::new("labwc");
    labwc
        .arg("--config-dir")
        .arg(Path::new(CONFIG).with_file_name("greeter"));
    for (key, value) in keyboard::settings() {
        labwc.env(key, value);
    }
    bail!("labwc: {}", labwc.exec())
}

/// Whether the compositor that started us is still there. Who logs in again
/// quickly gets a new one that is called the same.
fn same_screen(compositor: Option<&str>) -> bool {
    compositor.is_none_or(|pid| Path::new("/proc").join(pid).exists())
}

/// Runs the interface and starts it again if it crashes. When it ends by
/// itself, the session is over.
fn inside() -> Result<()> {
    // Documents, pictures and the like, in the language of the user. A desktop
    // does that at every login.
    let _ = Command::new("xdg-user-dirs-update").status();
    dress::list_programs();
    // Programs started through D-Bus or systemd need to find the screen.
    let _ = Command::new("dbus-update-activation-environment")
        .args(["--systemd", "WAYLAND_DISPLAY", "DISPLAY"])
        .args([
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_TYPE",
            "QT_QPA_PLATFORMTHEME",
            "XDG_CONFIG_DIRS",
            "XDG_MENU_PREFIX",
        ])
        .status();
    let extra: Vec<String> = std::env::var("PIDECK_SHELL_ARGUMENTS")
        .map(|text| text.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default();
    let compositor = std::env::var("LABWC_PID").ok();
    let mut brief = 0;
    let mut first = true;
    let result = loop {
        let begun = Instant::now();
        let end = Command::new("pideck-shell")
            .args(&extra)
            // Programs that start with the session are only started once.
            .env(
                "PIDECK_SESSION",
                if std::mem::take(&mut first) {
                    "first"
                } else {
                    "again"
                },
            )
            .env("QT_QPA_PLATFORM", "wayland")
            // The theme of KDE is only for its own programs.
            .env_remove("QT_QPA_PLATFORMTHEME")
            .status();
        match end {
            Ok(status) if status.success() => break Ok(()),
            Ok(status) if status.code() == Some(AGAIN) => {
                brief = 0;
                continue;
            }
            Ok(status) => eprintln!("pideck-shell ended: {status}"),
            Err(e) => break Err(anyhow::anyhow!("pideck-shell: {e}")),
        }
        if !same_screen(compositor.as_deref())
            || wayland_client::Connection::connect_to_env().is_err()
        {
            // The screen went first, there is nothing left to show.
            return Ok(());
        }
        brief = if begun.elapsed() < BRIEF {
            brief + 1
        } else {
            1
        };
        if brief >= ATTEMPTS {
            break Err(anyhow::anyhow!("pideck-shell crashes again and again"));
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    // Back to the login screen, from where the desktop is one step away.
    let _ = Command::new("labwc").arg("--exit").status();
    result
}

/// A key that concerns the whole deck, such as `volume-up`.
fn key() -> Result<()> {
    let name = std::env::args().nth(2).context("which key?")?;
    call_with("Key", &(name,))
}

/// Tells the interface about a key. They are bound in `rc.xml`.
fn call(method: &str) -> Result<()> {
    call_with(method, &())
}

fn call_with(
    method: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<()> {
    let bus = zbus::blocking::Connection::session().context("session bus")?;
    bus.call_method(
        Some("io.github.screase3d.PiDeck.Shell"),
        "/io/github/screase3d/PiDeck/Shell",
        Some("io.github.screase3d.PiDeck.Shell"),
        method,
        body,
    )
    .context("the interface does not answer")?;
    Ok(())
}
