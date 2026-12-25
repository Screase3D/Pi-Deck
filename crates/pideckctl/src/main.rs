//! Command line for everything the Pi-Deck daemon can do.

mod assistant;
mod client;
mod doctor;
mod mcp;
mod probe;
mod selftest;
mod steam;
mod text;

use std::io::Write;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use pideck_core::assistant::{Level, Request, Rubbish};
use pideck_core::boot::BootConfig;
use pideck_core::health::Hidden;
use pideck_core::journal::Status;
use pideck_core::services::ServiceState;
use pideck_core::snapshot::Snapshot;
use pideck_core::store::Config;
use pideck_core::stress::Verdict;
use pideck_core::trial::BootStatus;
use pideck_core::tuner::Limits;
use pideck_core::tweak::{Tweak, TweakState};
use pideck_core::update::Channel;
use pideck_core::{CurvePoint, FanCurve, FanSetting, Profile, Setting};
use serde_json::Value;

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
enum SteamAction {
    /// Fetch it if it is not there yet, and start it
    Start { address: Option<String> },
    /// Remove the client, the games stay
    Remove,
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
    /// Overclock with a trial start, test the stability, find the limit
    Clock {
        #[command(subcommand)]
        action: Option<ClockAction>,
    },
    /// Name, time zone, SSH and what starts after switching on
    System {
        #[command(subcommand)]
        action: Option<SystemAction>,
    },
    /// Shared folders of a NAS
    Share {
        #[command(subcommand)]
        action: Option<ShareAction>,
    },
    /// Look for the usual troubles
    Check {
        /// Carry out what the entry with this number suggests
        #[arg(long, value_name = "NUMBER")]
        fix: Option<usize>,
        /// Do not mention the entry with this number any more
        #[arg(long, value_name = "NUMBER", conflicts_with = "fix")]
        hide: Option<usize>,
        /// Mention a hidden entry again
        #[arg(long, value_name = "NUMBER", conflicts_with_all = ["fix", "hide"])]
        show: Option<usize>,
    },
    /// The assistant: its level, its suggestions, its connection
    Ai {
        #[command(subcommand)]
        action: Option<AiAction>,
    },
    /// Offer the tools of the deck to an assistant, on standard input and output
    Mcp,
    /// Show past warnings or set the temperature for new ones
    Warn {
        /// 60 to 85 °C, or `off`
        limit: Option<String>,
    },
    /// Install and remove programs of the catalogue
    App {
        #[command(subcommand)]
        action: Option<AppAction>,
    },
    /// Steam for ARM, a beta of Valve in your home folder
    Steam {
        #[command(subcommand)]
        action: SteamAction,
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
    /// Find out what really works on this deck, takes about a minute
    Selftest {
        /// Only this one, such as fan
        name: Option<String>,
    },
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
enum ClockAction {
    /// Restart once with these settings, everything not given is the default
    Try {
        /// Clock of the processor, 2400 is the default
        #[arg(long)]
        mhz: Option<u16>,
        /// Voltage on top of the regular one in millivolts
        #[arg(long, default_value_t = 0)]
        mv: u8,
        /// Clock of the 3D unit, 960 is the default
        #[arg(long)]
        gpu: Option<u16>,
        /// Run the SSD with PCIe generation 3
        #[arg(long)]
        pcie_gen3: bool,
        /// Give USB the full current although the supply did not announce 5 A
        #[arg(long)]
        usb_full_current: bool,
        /// Boot the kernel with 4 KiB pages
        #[arg(long)]
        small_pages: bool,
    },
    /// Keep the settings of the running trial
    Keep,
    /// Stop a trial, a search or a test
    Cancel,
    /// Go back to the regular settings, effective after a restart
    Stock,
    /// Load all cores and check their arithmetic
    Test {
        #[arg(default_value_t = 300)]
        seconds: u32,
    },
    /// Find the highest stable clock, restarts the deck many times
    Search {
        #[arg(long, default_value_t = 3000)]
        max_mhz: u16,
        #[arg(long, default_value_t = 45)]
        max_mv: u8,
    },
}

#[derive(Subcommand)]
enum SystemAction {
    /// Show the settings
    Show,
    /// Name of the deck in the network
    Name { name: String },
    /// Such as Europe/Berlin
    Timezone { zone: String },
    /// Such as de_DE.UTF-8, counts from the next login on
    Language { name: String },
    /// Such as de or us/altgr-intl, for the login screen and the console
    Keyboard { layout: String },
    /// Such as DE, the Wi-Fi follows its rules
    WifiCountry { code: String },
    /// Access over SSH
    Ssh { state: Switch },
    /// What the login screen starts, `pideck` for the deck without a desktop
    Session { id: String },
    /// Log in after switching on without asking for the password
    Autologin {
        state: Switch,
        /// Somebody else than you
        #[arg(long)]
        user: Option<String>,
    },
    /// Show the switches that make the system fit better, or use one
    Tweak {
        /// Such as wifi-awake
        name: Option<String>,
        state: Option<Switch>,
    },
    /// Show the services that start with the deck, or switch one
    Service {
        /// Such as cups or apt-daily.timer
        name: Option<String>,
        state: Option<Switch>,
    },
    /// Show what only costs space, or delete it
    Clean { what: Option<Clean> },
    /// Show updates of the system, or install them
    Upgrade {
        #[arg(long)]
        yes: bool,
    },
    /// Show what is left of an installation that was cut off, or finish it
    Repair {
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum ShareAction {
    /// Show them
    List,
    /// Add one, the password is read from the input
    Add {
        /// Name or address of the NAS
        host: String,
        /// What the folder is called there
        folder: String,
        /// Without it the folder has to be open to everybody
        #[arg(long)]
        user: Option<String>,
    },
    /// Remove one and forget its password
    Remove { id: String },
}

#[derive(Clone, Copy, ValueEnum)]
enum Clean {
    /// Installation files of packages
    Downloads,
    /// Packages nobody needs any more
    Orphans,
    /// Old messages of the system
    Log,
    /// Settings of packages that are gone
    Settings,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Switch {
    On,
    Off,
}

#[derive(Subcommand)]
enum AiAction {
    /// Show the level and the suggestions
    Show,
    /// Choose what the assistant may do
    Level { level: LevelName },
    /// Allow a suggestion
    Allow { id: u32 },
    /// Refuse a suggestion
    Refuse { id: u32 },
    /// Tell Claude Code about the tools of the deck
    Connect,
    /// Start Claude Code here and steer it from the phone or a browser
    Remote,
}

#[derive(Clone, Copy, ValueEnum)]
enum LevelName {
    /// No access
    Off,
    /// Looks and explains
    Read,
    /// Suggests changes, you decide
    Ask,
    /// Carries out what can be taken back
    Auto,
}

#[derive(Subcommand)]
enum AppAction {
    /// Show the catalogue
    List,
    Install {
        id: String,
    },
    Remove {
        id: String,
    },
    /// Show what could be uninstalled, the largest first
    Installed {
        /// Only what a handheld hardly needs
        #[arg(long)]
        spare: bool,
    },
    /// Uninstall programs beyond the catalogue
    Uninstall {
        /// Ids from `installed`, such as apt:gimp or group:kdegames
        #[arg(required = true)]
        ids: Vec<String>,
        /// Do it, without this it only says what would go
        #[arg(long)]
        yes: bool,
    },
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
    // Need no daemon.
    match args.command {
        Command::Ai {
            action: Some(AiAction::Connect),
        } => return assistant::connect(),
        Command::Ai {
            action: Some(AiAction::Remote),
        } => return assistant::remote(),
        Command::Steam {
            action: SteamAction::Start { address },
        } => return steam::start(address.as_deref()),
        Command::Steam {
            action: SteamAction::Remove,
        } => return steam::remove(),
        _ => {}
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
        Command::Warn { limit } => warn(&client, limit)?,
        Command::System { action } => system(&client, action)?,
        Command::Share { action } => share(&client, action)?,
        Command::Check { fix, hide, show } => check(&client, fix, hide, show)?,
        Command::Mcp => mcp::serve(&client, args.simulate)?,
        // Done above.
        Command::Steam { .. } => {}
        Command::Ai { action } => match action {
            None | Some(AiAction::Show) => assistant::show(&client)?,
            Some(AiAction::Level { level }) => {
                let level = match level {
                    LevelName::Off => Level::Off,
                    LevelName::Read => Level::Read,
                    LevelName::Ask => Level::Ask,
                    LevelName::Auto => Level::Auto,
                };
                assistant::set_level(&client, level)?;
            }
            Some(AiAction::Allow { id }) => assistant::decide(&client, id, true)?,
            Some(AiAction::Refuse { id }) => assistant::decide(&client, id, false)?,
            Some(AiAction::Connect | AiAction::Remote) => {}
        },
        Command::App { action } => app(&client, action)?,
        Command::Clock { action } => clock(&client, action)?,
        Command::BaseWatts { watts } => change(&client, &Setting::BaseWatts(watts))?,
        Command::Journal { limit } => journal(&client, limit)?,
        Command::Undo { id } => match client.undo(id)? {
            0 => println!("{}", restart_note()),
            undo => println!("{} {undo}", say("Zurückgenommen, Eintrag", "Undone, entry")),
        },
        Command::Update { action } => updates(&client, action)?,
        Command::Selftest { name } => selftest::run(&client, name.as_deref())?,
        Command::Doctor => unreachable!("handled above"),
    }
    Ok(())
}

fn check(
    client: &Client,
    fix: Option<usize>,
    hide: Option<usize>,
    show: Option<usize>,
) -> Result<()> {
    let report = client.check()?;
    if let Some(number) = hide.or(show) {
        let finding = number
            .checked_sub(1)
            .and_then(|i| report.findings.get(i))
            .context(say("diese Nummer gibt es nicht", "there is no such number"))?;
        let from = hide.map(|_| finding.severity);
        return change(
            client,
            &Setting::Hide(Hidden {
                id: finding.id.clone(),
                from,
            }),
        );
    }
    if let Some(number) = fix {
        let remedy = number
            .checked_sub(1)
            .and_then(|i| report.findings.get(i))
            .and_then(|f| f.remedy.as_ref())
            .context(say(
                "dafür gibt es keinen Vorschlag",
                "there is no suggestion for that",
            ))?;
        println!("{}", assistant::request(remedy));
        client.carry_out(remedy)?;
        return Ok(());
    }
    if report.findings.is_empty() {
        println!("{}", say("Nichts gefunden", "Nothing found"));
    }
    for (i, finding) in report.findings.iter().enumerate() {
        if finding.hidden {
            println!(
                "{:>3}  ({}) {}",
                i + 1,
                say("ausgeblendet", "hidden"),
                finding.text
            );
            continue;
        }
        println!("{:>3}  {}", i + 1, finding.text);
        if let Some(remedy) = &finding.remedy {
            println!(
                "     {} (pideckctl check --fix {})",
                assistant::request(remedy),
                i + 1
            );
        }
    }
    Ok(())
}

fn warn(client: &Client, limit: Option<String>) -> Result<()> {
    if let Some(limit) = limit {
        let limit = match limit.as_str() {
            "off" => 0,
            degrees => degrees.parse().context(say(
                "erwartet: 60 bis 85 oder off",
                "expected: 60 to 85 or off",
            ))?,
        };
        return change(client, &Setting::WarnTemp(limit));
    }
    println!(
        "{}",
        text::describe(&Setting::WarnTemp(client.settings()?.config.warn_temp))
    );
    for alert in client.alerts()?.iter().rev() {
        println!("{:<14} {}", text::age(alert.time), text::alert(alert));
    }
    Ok(())
}

/// Reads one line without showing it.
fn password(prompt: &str) -> Result<String> {
    use std::io::IsTerminal;
    let terminal = std::io::stdin().is_terminal();
    let show = |shown: bool| {
        if terminal {
            let _ = std::process::Command::new("stty")
                .arg(if shown { "echo" } else { "-echo" })
                .status();
        }
    };
    if terminal {
        print!("{prompt}: ");
        std::io::stdout().flush()?;
    }
    show(false);
    let mut line = String::new();
    let read = std::io::stdin().read_line(&mut line);
    show(true);
    if terminal {
        println!();
    }
    read?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

fn share(client: &Client, action: Option<ShareAction>) -> Result<()> {
    match action {
        None | Some(ShareAction::List) => {
            for one in client.shares()?.as_array().into_iter().flatten() {
                let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
                println!(
                    "{:<14} //{}/{}  {}",
                    text("id"),
                    text("host"),
                    text("name"),
                    text("path")
                );
            }
        }
        Some(ShareAction::Add { host, folder, user }) => {
            let secret = match &user {
                Some(user) => password(&format!("{} {user}", say("Passwort von", "Password of")))?,
                None => String::new(),
            };
            let id = client
                .add_share(&host, &folder, user.as_deref().unwrap_or_default(), &secret)
                .map_err(|e| match e.root_cause().to_string() {
                    text if text.ends_with("password") => {
                        anyhow::anyhow!(say(
                            "Name oder Passwort stimmt nicht",
                            "wrong user or password"
                        ))
                    }
                    text if text.ends_with("missing") => {
                        anyhow::anyhow!(say(
                            "Diesen Ordner gibt es dort nicht",
                            "there is no such folder"
                        ))
                    }
                    text if text.ends_with("unreachable") => {
                        anyhow::anyhow!(say("Nicht erreichbar", "cannot be reached"))
                    }
                    _ => e,
                })?;
            println!("{}: {id}", say("Verbunden", "Connected"));
        }
        Some(ShareAction::Remove { id }) => {
            client.remove_share(&id)?;
            println!("{}", say("Entfernt", "Removed"));
        }
    }
    Ok(())
}

fn system(client: &Client, action: Option<SystemAction>) -> Result<()> {
    match action {
        None | Some(SystemAction::Show) => {
            let host = client.host()?;
            for setting in [
                Setting::Hostname(host.hostname),
                Setting::Timezone(host.timezone),
                Setting::Language(host.language),
                Setting::Keyboard(host.keyboard),
            ]
            .into_iter()
            .chain(host.wifi_country.map(Setting::WifiCountry))
            .chain(host.ssh.map(Setting::Ssh))
            .chain(host.session.map(Setting::Session))
            .chain(
                host.login_screen
                    .map(|_| Setting::Autologin(host.autologin_user.unwrap_or_default())),
            ) {
                println!("{}", describe(&setting));
            }
            let ids: Vec<_> = host.sessions.iter().map(|s| s.id.as_str()).collect();
            println!("{} {}", say("Zur Wahl:", "Available:"), ids.join(", "));
            Ok(())
        }
        Some(SystemAction::Name { name }) => change(client, &Setting::Hostname(name)),
        Some(SystemAction::Timezone { zone }) => change(client, &Setting::Timezone(zone)),
        Some(SystemAction::Language { name }) => change(client, &Setting::Language(name)),
        Some(SystemAction::Keyboard { layout }) => change(client, &Setting::Keyboard(layout)),
        Some(SystemAction::WifiCountry { code }) => change(client, &Setting::WifiCountry(code)),
        Some(SystemAction::Ssh { state }) => change(client, &Setting::Ssh(state == Switch::On)),
        Some(SystemAction::Tweak {
            name: Some(name),
            state,
        }) => change(
            client,
            &Setting::Tweak(TweakState {
                id: Tweak::parse(&name)?,
                on: state != Some(Switch::Off),
            }),
        ),
        Some(SystemAction::Tweak { name: None, .. }) => {
            let found = client.tweaks()?;
            for one in found["tweaks"].as_array().into_iter().flatten() {
                let state = match (&one["on"], &one["possible"]) {
                    (Value::Bool(true), _) => say("an", "on"),
                    (_, Value::Bool(true)) => say("aus", "off"),
                    _ => say("hier nicht möglich", "not possible here"),
                };
                println!("{:<18}{state}", one["id"].as_str().unwrap_or_default());
            }
            Ok(())
        }
        Some(SystemAction::Service {
            name: Some(name),
            state,
        }) => {
            let unit = if name.contains('.') {
                name
            } else {
                format!("{name}.service")
            };
            change(
                client,
                &Setting::Service(ServiceState {
                    unit,
                    enabled: state != Some(Switch::Off),
                }),
            )
        }
        Some(SystemAction::Service { name: None, .. }) => {
            for one in client.services()? {
                println!(
                    "{:<4} {:<38} {:>4} MB  {}",
                    if one.enabled {
                        say("an", "on")
                    } else {
                        say("aus", "off")
                    },
                    one.unit,
                    one.memory / 1_000_000,
                    one.about
                );
            }
            Ok(())
        }
        Some(SystemAction::Session { id }) => change(client, &Setting::Session(id)),
        Some(SystemAction::Autologin { state, user }) => {
            // With sudo it is about who has asked, not about root.
            let me = || {
                ["SUDO_USER", "USER"]
                    .iter()
                    .find_map(|name| std::env::var(name).ok())
            };
            let user = match state {
                Switch::Off => String::new(),
                Switch::On => user
                    .or_else(me)
                    .filter(|name| !name.is_empty())
                    .context(say("Für wen? --user", "For whom? --user"))?,
            };
            change(client, &Setting::Autologin(user))
        }
        Some(SystemAction::Clean { what: Some(what) }) => {
            let what = match what {
                Clean::Downloads => Rubbish::Downloads,
                Clean::Orphans => Rubbish::Orphans,
                Clean::Log => Rubbish::Log,
                Clean::Settings => Rubbish::Settings,
            };
            client.carry_out(&Request::Clean { what })?;
            follow_job(client, "apt")
        }
        Some(SystemAction::Clean { what: None }) => {
            let found = client.leftovers()?;
            let size = |key: &str| found[key].as_u64().unwrap_or_default() / 1_000_000;
            for (key, name) in [
                (
                    "downloads",
                    say("Installationsdateien", "installation files"),
                ),
                ("orphans", say("ungenutzte Pakete", "unused packages")),
                ("log", say("alte Systemmeldungen", "old system messages")),
            ] {
                println!("{key:<10} {:>6} MB  {name}", size(key));
            }
            for name in found["names"].as_array().into_iter().flatten() {
                println!("           {}", name.as_str().unwrap_or_default());
            }
            let left = found["settings"].as_array().map_or(0, Vec::len);
            println!(
                "settings   {left:>6}     {}",
                say(
                    "Einstellungen entfernter Pakete",
                    "settings of removed packages"
                )
            );
            println!(
                "{}",
                say(
                    "Löschen zum Beispiel mit: pideckctl system clean downloads. Zurücknehmen geht nicht.",
                    "Delete it for example with: pideckctl system clean downloads. There is no way back."
                )
            );
            Ok(())
        }
        Some(SystemAction::Repair { yes }) => {
            if yes {
                client.carry_out(&Request::Repair)?;
                return follow_job(client, "apt");
            }
            let plan = client.preview_repair()?;
            let lines = [
                (say("nicht fertig", "unfinished"), &plan.unfinished),
                (say("kommt dazu", "comes along"), &plan.install),
                (say("wird erneuert", "gets renewed"), &plan.upgrade),
                (say("wird entfernt", "is removed"), &plan.remove),
            ];
            if lines.iter().all(|(_, names)| names.is_empty()) {
                println!("{}", say("Alles in Ordnung.", "Everything is fine."));
                return Ok(());
            }
            for (what, names) in lines.iter().filter(|(_, names)| !names.is_empty()) {
                println!("{what}: {}", names.join(", "));
            }
            println!(
                "{}",
                say(
                    "Reparieren mit --yes, zurücknehmen geht nicht.",
                    "Repair it with --yes, there is no way back."
                )
            );
            Ok(())
        }
        Some(SystemAction::Upgrade { yes }) => {
            if yes {
                client.upgrade()?;
                return follow_job(client, "apt");
            }
            let plan = client.preview_upgrade()?;
            for name in &plan.upgrade {
                println!("{name}");
            }
            println!(
                "{} {}, {} MB. {}",
                plan.upgrade.len(),
                say("Pakete", "packages"),
                plan.download / 1_000_000,
                say(
                    "Installieren mit --yes, zurücknehmen geht nicht.",
                    "Install them with --yes, there is no way back."
                )
            );
            Ok(())
        }
    }
}

fn app(client: &Client, action: Option<AppAction>) -> Result<()> {
    let (id, install) = match action {
        None | Some(AppAction::List) => {
            for app in client.apps()? {
                println!(
                    "{} {:<13} {:<15} {}",
                    if app.installed { "✓" } else { " " },
                    app.id,
                    app.name,
                    if say("de", "en") == "de" {
                        app.de
                    } else {
                        app.en
                    },
                );
            }
            return Ok(());
        }
        Some(AppAction::Installed { spare }) => return installed(client, spare),
        Some(AppAction::Uninstall { ids, yes }) => return uninstall(client, ids, yes),
        Some(AppAction::Install { id }) => (id, true),
        Some(AppAction::Remove { id }) => (id, false),
    };
    client.change_app(&id, install)?;
    follow_job(client, &id)
}

fn installed(client: &Client, spare: bool) -> Result<()> {
    let mut all = client.programs()?;
    all.retain(|one| !spare || one["kind"] == "group");
    all.sort_by_key(|one| std::cmp::Reverse(one["size"].as_u64()));
    for one in &all {
        let name = one[say("name_de", "name")].as_str().unwrap_or_default();
        println!(
            "{:>5} MB  {:<36} {name}",
            one["size"].as_u64().unwrap_or_default() / 1_000_000,
            one["id"].as_str().unwrap_or_default(),
        );
    }
    Ok(())
}

fn uninstall(client: &Client, ids: Vec<String>, yes: bool) -> Result<()> {
    let found = client.preview_removal(&ids)?;
    let names = |key: &str| {
        let list = found[key].as_array().into_iter().flatten();
        list.filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let blocked = names("blocked");
    if !blocked.is_empty() {
        bail!(
            "{} {blocked}",
            say(
                "Geht nicht, noch gebraucht von:",
                "Not possible, still needed by:"
            )
        );
    }
    let also = names("also");
    if !also.is_empty() {
        println!("{} {also}", say("Geht mit:", "Goes along:"));
    }
    println!("{} {}", say("Pakete:", "Packages:"), names("packages"));
    println!(
        "{} {} MB",
        say("Frei werden", "Becomes free:"),
        found["frees"].as_u64().unwrap_or_default() / 1_000_000
    );
    if !yes {
        println!(
            "{}",
            say(
                "Entfernen mit --yes. Der Verlauf bringt alles zurück.",
                "Remove it with --yes. The journal brings everything back."
            )
        );
        return Ok(());
    }
    client.carry_out(&Request::Uninstall { ids })?;
    follow_job(client, "apt")
}

fn follow_job(client: &Client, name: &str) -> Result<()> {
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let status = client.app_status()?;
        if status.phase == "idle" {
            println!();
            if let Some(fault) = status.fault {
                bail!("{fault}");
            }
            println!("{}", say("Fertig", "Done"));
            return Ok(());
        }
        let progress = status
            .progress
            .map_or_else(|| "…".into(), |p| format!("{p} %"));
        print!("\r{name}: {progress:<8}");
        std::io::stdout().flush()?;
    }
}

fn restart_note() -> &'static str {
    say(
        "Das Deck startet gleich einmal damit. Abbrechen mit: pideckctl clock cancel",
        "The deck is about to start once with this. Stop it with: pideckctl clock cancel",
    )
}

fn clock(client: &Client, action: Option<ClockAction>) -> Result<()> {
    match action {
        None => print_clock(&client.boot()?),
        Some(ClockAction::Try {
            mhz,
            mv,
            gpu,
            pcie_gen3,
            usb_full_current,
            small_pages,
        }) => {
            client.try_boot(&BootConfig {
                arm_mhz: mhz,
                voltage_mv: mv,
                gpu_mhz: gpu,
                pcie_gen3,
                usb_full_current,
                small_pages,
            })?;
            println!("{}", restart_note());
        }
        Some(ClockAction::Keep) => {
            let id = client.keep_boot()?;
            println!("{} {id}", say("Übernommen, Eintrag", "Kept, entry"));
        }
        Some(ClockAction::Cancel) => {
            client.cancel_boot()?;
            println!("{}", say("Abgebrochen", "Stopped"));
        }
        Some(ClockAction::Stock) => {
            change(client, &Setting::Boot(BootConfig::default()))?;
            if client.boot()?.restart_needed {
                println!("{}", say("Gilt nach einem Neustart", "Takes a restart"));
            }
        }
        Some(ClockAction::Search { max_mhz, max_mv }) => {
            client.search_clock(&Limits {
                mhz: max_mhz,
                mv: max_mv,
            })?;
            println!(
                "{}",
                say(
                    "Die Suche läuft. Das Deck startet dabei mehrmals neu.",
                    "The search is running. The deck will restart several times.",
                )
            );
        }
        Some(ClockAction::Test { seconds }) => {
            client.stress(seconds)?;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let test = client.boot()?.test;
                print!(
                    "\r{:>4}/{} s  {} {}  {} {}  {} °C   ",
                    test.elapsed,
                    test.seconds,
                    test.rounds,
                    say("Runden", "rounds"),
                    test.errors,
                    say("Fehler", "errors"),
                    test.peak_c.map_or("–".into(), |t| decimal(t, 0)),
                );
                std::io::stdout().flush()?;
                if let (false, Some(verdict)) = (test.running, test.verdict) {
                    println!("\n{}", text::verdict(verdict));
                    if verdict != Verdict::Passed {
                        std::process::exit(2);
                    }
                    break;
                }
            }
        }
    }
    Ok(())
}

fn print_clock(status: &BootStatus) {
    if !status.available {
        println!(
            "{}",
            say("Keine config.txt gefunden", "No config.txt was found")
        );
        return;
    }
    let row = |name: &str, value: String| println!("{name:<14}{value}");
    row(say("Läuft mit", "Running"), text::boot(&status.running));
    if status.restart_needed {
        row(
            say("Nach Neustart", "After restart"),
            text::boot(&status.saved),
        );
    }
    if let Some(trial) = &status.trial {
        let state = if trial.running {
            say("Probestart läuft", "Trial is running")
        } else {
            say("Probestart steht an", "Trial is about to start")
        };
        println!("{state}, pideckctl clock keep {} cancel", say("oder", "or"));
    }
    if let Some(last) = &status.last {
        row(
            say("Letzte Probe", "Last trial"),
            format!(
                "{}: {}",
                text::boot(&last.config),
                text::verdict(last.verdict)
            ),
        );
    }
    if !status.foreign.is_empty() {
        row(
            say("Eigene Zeilen", "Own lines"),
            format!("config.txt: {}", status.foreign.join(", ")),
        );
    }
    if let Some(tuner) = &status.tuner {
        for step in &tuner.steps {
            println!(
                "  {} MHz  +{:>2} mV  {:>3} °C  {}",
                step.mhz,
                step.mv,
                step.peak_c.map_or("–".into(), |t| decimal(t, 0)),
                text::verdict(step.verdict)
            );
        }
    }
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
