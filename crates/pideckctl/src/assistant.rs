//! Commands around the assistant: its level, its suggestions and the
//! connection to Claude Code.

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result, bail};
use pideck_core::assistant::{Level, Proposal, ProposalState, Request, Rubbish};
use pideck_core::{Setting, catalog};

use crate::client::Client;
use crate::text::{self, age, describe, say};

/// The tools only look and suggest, the daemon decides. Asking for each call
/// would be of no use. Deciding is up to the user, though.
const PERMISSIONS: &str = r#"{
  "permissions": {
    "allow": ["mcp__pideck__*"],
    "deny": ["Bash(pideckctl ai *)", "Bash(pideckctl check --fix *)"]
  }
}
"#;

/// Explains the deck to a session of Claude Code that runs on it.
const GUIDE: &str = include_str!("../assets/assistant.md");

pub fn request(request: &Request) -> String {
    let program = |id: &str| catalog::find(id).map_or(id.to_owned(), |a| a.name.to_owned());
    match request {
        Request::Set { setting } => describe(setting),
        Request::TryBoot { config } => {
            format!(
                "{} {}",
                say("Probestart:", "Trial start:"),
                text::boot(config)
            )
        }
        Request::Install { id } => format!("{} {}", program(id), say("installieren", "install")),
        Request::Remove { id } => format!("{} {}", program(id), say("entfernen", "remove")),
        Request::Uninstall { ids } => {
            let names: Vec<&str> = ids
                .iter()
                .map(|id| id.split_once(':').map_or(id.as_str(), |(_, name)| name))
                .collect();
            format!("{} {}", say("Entfernen:", "Remove:"), names.join(", "))
        }
        Request::Undo { entry } => {
            format!(
                "{} {entry}",
                say("Zurücknehmen: Änderung", "Take back change")
            )
        }
        Request::Restart { unit } => format!("{} {unit}", say("Neu starten:", "Start again:")),
        Request::AddParts => say(
            "Fehlende Teile nachinstallieren",
            "Install the missing parts",
        )
        .into(),
        Request::Upgrade => say("System aktualisieren", "Update the system").into(),
        Request::Repair => say("Pakete reparieren", "Repair the packages").into(),
        Request::Clean { what } => match what {
            Rubbish::Downloads => say(
                "Heruntergeladene Pakete löschen",
                "Delete downloaded packages",
            ),
            Rubbish::Orphans => say("Ungenutzte Pakete entfernen", "Remove unused packages"),
            Rubbish::Settings => say(
                "Einstellungen entfernter Pakete löschen",
                "Delete the settings of removed packages",
            ),
            Rubbish::Log => say("Alte Systemmeldungen löschen", "Delete old system messages"),
        }
        .into(),
        Request::StressTest { seconds } => {
            format!(
                "{} {} min",
                say("Belastungstest,", "Stress test,"),
                seconds / 60
            )
        }
    }
}

pub fn show(client: &Client) -> Result<()> {
    let status = client.assistant()?;
    println!("{}", describe(&Setting::Assistant(status.level)));
    for proposal in &status.proposals {
        print_proposal(proposal);
    }
    Ok(())
}

fn print_proposal(p: &Proposal) {
    let state = match p.state {
        ProposalState::Waiting => say("wartet", "waiting"),
        ProposalState::Rejected => say("abgelehnt", "refused"),
        ProposalState::Done => say("erledigt", "done"),
        ProposalState::Failed => say("fehlgeschlagen", "failed"),
    };
    println!(
        "{:>5}  {:<14} {}  {state}",
        p.id,
        age(p.time),
        request(&p.request)
    );
    println!("       „{}“", p.reason);
    if let Some(error) = &p.error {
        println!("       {error}");
    }
}

pub fn set_level(client: &Client, level: Level) -> Result<()> {
    client.set(&Setting::Assistant(level))?;
    println!("{}", describe(&Setting::Assistant(level)));
    Ok(())
}

pub fn decide(client: &Client, id: u32, accept: bool) -> Result<()> {
    print_proposal(&client.decide(id, accept)?);
    Ok(())
}

fn home(path: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(std::env::var_os("HOME").context("HOME")?).join(path))
}

/// Its own installer puts it where not every desktop looks.
fn claude() -> Command {
    let own = home(".local/bin/claude").ok().filter(|p| p.exists());
    let in_path = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join("claude").exists()));
    match own {
        Some(path) if !in_path => Command::new(path),
        _ => Command::new("claude"),
    }
}

fn missing(error: &std::io::Error) -> anyhow::Error {
    if error.kind() == std::io::ErrorKind::NotFound {
        anyhow::anyhow!(
            "{}",
            say(
                "Claude Code ist nicht installiert: pideckctl app install claude-code",
                "Claude Code is not installed: pideckctl app install claude-code"
            )
        )
    } else {
        anyhow::anyhow!("claude: {error}")
    }
}

/// Makes the tools known to Claude Code, for every directory of this user.
pub fn connect() -> Result<()> {
    let known = claude()
        .args(["mcp", "get", "pideck"])
        .output()
        .map_err(|e| missing(&e))?;
    if !known.status.success() {
        let added = claude()
            .args(["mcp", "add", "--scope", "user", "--transport", "stdio"])
            .args(["pideck", "--", "pideckctl", "mcp"])
            .status()
            .map_err(|e| missing(&e))?;
        if !added.success() {
            bail!(
                "{}",
                say("Claude Code hat abgelehnt", "Claude Code refused")
            );
        }
    }
    println!(
        "{}",
        say(
            "Claude Code kennt jetzt die Werkzeuge des Decks.",
            "Claude Code now knows the tools of the deck."
        )
    );
    Ok(())
}

/// Lets a session on this deck be steered from the phone or a browser.
pub fn remote() -> Result<()> {
    connect()?;
    let base = match std::env::var_os("XDG_DATA_HOME") {
        Some(path) => PathBuf::from(path),
        None => home(".local/share")?,
    };
    let directory = base.join("pideck/assistant");
    std::fs::create_dir_all(directory.join(".claude"))?;
    std::fs::write(directory.join("CLAUDE.md"), GUIDE)?;
    std::fs::write(directory.join(".claude/settings.json"), PERMISSIONS)?;
    let end = claude()
        .arg("remote-control")
        .current_dir(&directory)
        .status()
        .map_err(|e| missing(&e))?;
    if !end.success() && std::io::stdin().is_terminal() {
        // The window would close before anybody can read why.
        println!("\n{}", say("Weiter mit Enter", "Press Enter to go on"));
        std::io::stdin().read_line(&mut String::new())?;
    }
    Ok(())
}
