//! Command line for everything the Pi-Deck daemon can do.

mod client;
mod doctor;
mod text;

use std::time::Duration;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use pideck_core::journal::Status;
use pideck_core::snapshot::Snapshot;
use pideck_core::store::Config;
use pideck_core::update::Channel;
use pideck_core::{CurvePoint, FanCurve, FanSetting, Profile, Setting};

use crate::client::{Client, UpdateStatus};
use crate::text::{age, decimal, describe, say};

#[derive(Parser)]
#[command(
    name = "pideckctl",
    version,
    about = "Control Pi-Deck from the command line"
)]
struct Args {
    /// Talk to a simulated daemon on the session bus.
    #[arg(long, global = true)]
    simulate: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show clock, temperature, fan and power
    Status {
        /// Refresh every second until Ctrl+C
        #[arg(long, short)]
        watch: bool,
        /// Print the raw readings
        #[arg(long)]
        json: bool,
    },
    /// Show or switch the profile
    Profile { name: Option<ProfileName> },
    /// Show or change the fan curve
    Fan {
        #[command(subcommand)]
        action: Option<FanAction>,
    },
    /// Set the estimated draw of display, USB and SSD in watts
    BaseWatts { watts: f32 },
    /// List what was changed
    Journal {
        #[arg(long, short = 'n', default_value_t = 15)]
        limit: u32,
    },
    /// Take back a change from the journal
    Undo { id: i64 },
    /// Load a new version of Pi-Deck from GitHub
    Update {
        #[command(subcommand)]
        action: Option<UpdateAction>,
    },
    /// Collect facts about this machine, only reads
    Doctor,
}

#[derive(Clone, Copy, ValueEnum)]
enum ProfileName {
    #[value(alias = "leise")]
    Quiet,
    #[value(alias = "balance")]
    Balanced,
    Turbo,
}

#[derive(Clone, Copy, ValueEnum)]
enum Preset {
    #[value(alias = "leise")]
    Quiet,
    Normal,
    #[value(alias = "kuehl")]
    Cool,
}

#[derive(Subcommand)]
enum FanAction {
    /// Use one of the presets
    Preset { name: Preset },
    /// Draw a curve from points like 40:10 60:50 80:100
    Set {
        #[arg(required = true, num_args = 2..=8, value_parser = parse_point)]
        points: Vec<CurvePoint>,
        /// Degrees the temperature has to fall before the fan slows down
        #[arg(long, default_value_t = 5)]
        hysteresis: u8,
        /// Stop the fan below this temperature
        #[arg(long)]
        off_below: Option<u8>,
    },
    /// Let the curve follow the profile
    Follow,
    /// Leave the fan to the kernel
    Firmware,
}

#[derive(Subcommand)]
enum UpdateAction {
    /// Ask GitHub for a newer version
    Check,
    /// Download and install the newer version
    Install,
    /// Choose between finished versions and previews
    Channel { name: ChannelName },
}

#[derive(Clone, Copy, ValueEnum)]
enum ChannelName {
    Stable,
    Beta,
}

fn parse_point(text: &str) -> Result<CurvePoint, String> {
    let parse = || {
        let (temp, speed) = text.split_once(':')?;
        Some(CurvePoint {
            temp: temp.parse().ok()?,
            speed: speed.parse().ok()?,
        })
    };
    parse().ok_or_else(|| "expected TEMPERATURE:PERCENT, for example 60:50".into())
}

fn main() {
    // Rust ignores SIGPIPE, so `pideckctl journal | head` would end in a panic.
    // SAFETY: called before any other thread exists.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    if let Err(e) = run(Args::parse()) {
        eprintln!("pideckctl: {e:#}");
        std::process::exit(1);
    }
}

fn run(args: Args) -> Result<()> {
    if matches!(args.command, Command::Doctor) {
        doctor::run();
        return Ok(());
    }
    let client = Client::connect(args.simulate)?;
    match args.command {
        Command::Status { json: true, .. } => println!("{}", client.snapshot_json()?),
        Command::Status { watch, .. } => status(&client, watch)?,
        Command::Profile { name: None } => {
            println!("{}", text::profile(client.settings()?.config.profile));
        }
        Command::Profile { name: Some(name) } => {
            let profile = match name {
                ProfileName::Quiet => Profile::Quiet,
                ProfileName::Balanced => Profile::Balanced,
                ProfileName::Turbo => Profile::Turbo,
            };
            change(&client, &Setting::Profile(profile))?;
        }
        Command::Fan { action } => fan(&client, action)?,
        Command::BaseWatts { watts } => change(&client, &Setting::BaseWatts(watts))?,
        Command::Journal { limit } => journal(&client, limit)?,
        Command::Undo { id } => {
            let undo = client.undo(id)?;
            println!("{} {undo}", say("Zurückgenommen, Eintrag", "Undone, entry"));
        }
        Command::Update { action } => updates(&client, action)?,
        Command::Doctor => unreachable!("handled above"),
    }
    Ok(())
}

fn change(client: &Client, setting: &Setting) -> Result<()> {
    match client.set(setting)? {
        0 => println!("{}", say("War schon so eingestellt", "Already set")),
        id => println!(
            "{} ({} pideckctl undo {id})",
            describe(setting),
            say("zurück mit", "take back with")
        ),
    }
    Ok(())
}

fn status(client: &Client, watch: bool) -> Result<()> {
    loop {
        let snapshot = client.snapshot()?;
        if watch {
            print!("\x1b[2J\x1b[H");
        }
        print_status(&snapshot);
        if !watch {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn print_status(s: &Snapshot) {
    let unknown = || "–".to_owned();
    let line = |name: &str, value: String| println!("{name:<14} {value}");
    if s.simulated {
        println!(
            "{}",
            say("Simulation, keine echten Werte", "Simulation, not real")
        );
    }
    if let Ok(profile) = Profile::parse(&s.profile) {
        line(say("Profil", "Profile"), text::profile(profile).into());
    }
    line(
        "CPU",
        format!(
            "{} %, {} MHz ({} {} MHz)",
            s.cpu.usage.round(),
            s.cpu.mhz.map_or_else(unknown, |m| m.to_string()),
            say("höchstens", "at most"),
            s.cpu.limit_mhz.map_or_else(unknown, |m| m.to_string()),
        ),
    );
    line(
        say("Temperatur", "Temperature"),
        s.temp_c
            .map_or_else(unknown, |t| format!("{} °C", decimal(t, 1))),
    );
    let fan = match (s.fan.percent, s.fan.rpm) {
        (Some(p), Some(rpm)) => format!("{p} %, {rpm} rpm"),
        (Some(p), None) => format!("{p} %"),
        _ => say("kein regelbarer Lüfter", "no controllable fan").into(),
    };
    line(say("Lüfter", "Fan"), fan);
    let p = &s.power;
    if let (Some(total), Some(cpu)) = (p.total_w, p.cpu_w) {
        line(
            say("Leistung", "Power"),
            format!(
                "{} W ({} {} W, {} {} W)",
                decimal(total, 1),
                say("Prozessor", "processor"),
                decimal(cpu, 1),
                say("geschätzt", "estimated"),
                decimal(p.base_w, 1),
            ),
        );
    }
    if let Some(volts) = p.input_v {
        line(say("Eingang", "Input"), format!("{} V", decimal(volts, 2)));
    }
    if let Some(t) = s.throttle {
        let state = if t.under_voltage {
            say("Unterspannung!", "Under-voltage!")
        } else if t.throttled || t.soft_limit {
            say("gedrosselt", "throttled")
        } else if t.under_voltage_seen {
            say(
                "jetzt keine, seit dem Start gab es Unterspannung",
                "none now, under-voltage since boot",
            )
        } else if t.throttled_seen || t.soft_limit_seen {
            say(
                "jetzt keine, seit dem Start wurde gedrosselt",
                "none now, throttled since boot",
            )
        } else {
            say("keine", "none")
        };
        line(say("Drosselung", "Throttling"), state.into());
    }
    line(
        "RAM",
        format!("{} / {} MB", s.memory.used_mb, s.memory.total_mb),
    );
    if let Some(ssd) = &s.ssd {
        line(
            "SSD",
            format!(
                "{} °C, PCIe Gen {}",
                ssd.temp_c.map_or_else(unknown, |t| t.round().to_string()),
                ssd.pcie_gen.map_or_else(unknown, |g| g.to_string()),
            ),
        );
    }
}

fn fan(client: &Client, action: Option<FanAction>) -> Result<()> {
    let custom = |curve| Setting::Fan(FanSetting::Custom { curve });
    match action {
        None => {
            let settings = client.settings()?;
            println!("{}", text::fan(&settings.config.fan));
            print_curve(&settings.active_curve);
        }
        Some(FanAction::Preset { name }) => {
            let curve = match name {
                Preset::Quiet => FanCurve::quiet(),
                Preset::Normal => FanCurve::normal(),
                Preset::Cool => FanCurve::cool(),
            };
            change(client, &custom(curve))?;
        }
        Some(FanAction::Set {
            points,
            hysteresis,
            off_below,
        }) => {
            let curve = FanCurve {
                points,
                hysteresis,
                off_below,
            };
            change(client, &custom(curve))?;
        }
        Some(FanAction::Follow) => change(client, &Setting::Fan(FanSetting::FollowProfile))?,
        Some(FanAction::Firmware) => change(client, &Setting::Fan(FanSetting::Firmware))?,
    }
    Ok(())
}

fn print_curve(curve: &FanCurve) {
    for p in &curve.points {
        let bar = "/".repeat(usize::from(p.speed) / 4);
        println!("{:>3} °C {:>4} % {bar}", p.temp, p.speed);
    }
    println!("{} {} °C", say("Hysterese", "Hysteresis"), curve.hysteresis);
}

fn journal(client: &Client, limit: u32) -> Result<()> {
    let entries = client.journal(limit)?;
    if entries.is_empty() {
        println!("{}", say("Noch nichts geändert", "Nothing changed yet"));
    }
    for e in entries {
        let state = match e.status {
            Status::Applied if e.undone_by.is_some() => say("  zurückgenommen", "  undone"),
            Status::Applied => "",
            Status::Pending => say("  läuft", "  running"),
            Status::Failed => say("  fehlgeschlagen", "  failed"),
            Status::Interrupted => say("  unterbrochen", "  interrupted"),
        };
        println!(
            "{:>5}  {:<14} {}{state}",
            e.id,
            age(e.time),
            describe(&e.after)
        );
        if let Some(error) = e.error {
            println!("{:>22}{error}", "");
        }
    }
    Ok(())
}

fn updates(client: &Client, action: Option<UpdateAction>) -> Result<()> {
    match action {
        None => print_update(&client.update_status()?),
        Some(UpdateAction::Check) => print_update(&client.update_check()?),
        Some(UpdateAction::Channel { name }) => {
            let channel = match name {
                ChannelName::Stable => Channel::Stable,
                ChannelName::Beta => Channel::Beta,
            };
            change(client, &Setting::UpdateChannel(channel))?;
        }
        Some(UpdateAction::Install) => {
            let status = client.update_check()?;
            print_update(&status);
            if status.offered.is_none() {
                return Ok(());
            }
            client.update_install()?;
            println!(
                "{}",
                say(
                    "Installiere, das dauert einen Moment …",
                    "Installing, one moment …"
                )
            );
            wait_for_update(client, &status)?;
        }
    }
    Ok(())
}

/// The daemon restarts during the installation, so it is gone for a while.
fn wait_for_update(client: &Client, before: &UpdateStatus) -> Result<()> {
    for _ in 0..180 {
        std::thread::sleep(Duration::from_secs(1));
        let Ok(now) = client.update_status() else {
            continue;
        };
        if now.installed != before.installed {
            println!(
                "{} {}",
                say("Fertig, jetzt läuft", "Done, now running"),
                now.installed
            );
            return Ok(());
        }
        if let Some(fault) = now.fault {
            bail!("{}", fault.message);
        }
    }
    bail!(
        "{}",
        say(
            "keine Rückmeldung, siehe journalctl -u pideck-update",
            "no answer, see journalctl -u pideck-update"
        )
    )
}

fn print_update(status: &UpdateStatus) {
    println!(
        "{:<14} {}",
        say("Installiert", "Installed"),
        status.installed
    );
    if let Some(offered) = &status.offered {
        println!(
            "{:<14} {} ({} MB)",
            say("Verfügbar", "Available"),
            offered.version,
            decimal(offered.size as f32 / 1e6, 1)
        );
        // Written by other people, so control characters are left out.
        let notes: String = offered
            .notes
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect();
        if !notes.trim().is_empty() {
            println!("\n{}\n", notes.trim());
        }
        println!(
            "{} pideckctl update install",
            say("Installieren mit", "Install with")
        );
    } else if let Some(fault) = &status.fault {
        println!("{:<14} {}", say("Fehler", "Error"), fault.message);
    } else if status.checked.is_some() {
        println!(
            "{}",
            say("Das ist die neueste Version", "This is the newest version")
        );
    } else {
        println!(
            "{} pideckctl update check",
            say("Nachsehen mit", "Look for updates with")
        );
    }
}

/// What the daemon returns for `Settings.Get`.
#[derive(serde::Deserialize)]
struct Settings {
    config: Config,
    active_curve: FanCurve,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn arguments_are_consistent() {
        Args::command().debug_assert();
    }

    #[test]
    fn reads_curve_points() {
        assert_eq!(
            parse_point("60:50"),
            Ok(CurvePoint {
                temp: 60,
                speed: 50
            })
        );
        for bad in ["60", "60:", "a:b", "60:500", "-1:3"] {
            assert!(parse_point(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn accepts_german_profile_names() {
        let args = Args::parse_from(["pideckctl", "profile", "leise"]);
        assert!(matches!(
            args.command,
            Command::Profile {
                name: Some(ProfileName::Quiet)
            }
        ));
    }
}
