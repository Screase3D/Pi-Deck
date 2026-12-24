//! The part of the self test that needs neither eyes nor fingers. The rest is
//! in the interface.

use std::io::Write;

use anyhow::Result;
use pideck_core::selftest::{Answer, Check, Outcome};

use crate::client::{Client, NotAllowed};
use crate::text::say;

fn title(check: Check) -> &'static str {
    match check {
        Check::Software => say("Version und System", "Version and system"),
        Check::Parts => say("Zusatzpakete", "Extra packages"),
        Check::Sensors => say("Messwerte", "Readings"),
        Check::Power => say("Strom", "Power"),
        Check::Fan => say("Lüfter", "Fan"),
        Check::Undo => say("Ändern und zurücknehmen", "Change and take back"),
        Check::Trial => say("Probestart", "Trial start"),
        Check::Watchdog => "Watchdog",
        Check::Ssd => "SSD",
        Check::Disk => say("Schreiben und lesen", "Write and read"),
        Check::Switches => say("Schalter", "Switches"),
        Check::Secrets => say("Zugangsdaten", "Passwords"),
        Check::Services => say("Dienste", "Services"),
        Check::Packages => say("Pakete", "Packages"),
        Check::Time => say("Uhrzeit", "Time"),
        Check::Online => say("Internet und Updates", "Internet and updates"),
        Check::Shares => say("Freigaben", "Shared folders"),
        Check::Health => say("Befunde", "Findings"),
    }
}

fn mark(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Passed => "ok",
        Outcome::Doubt => say("unklar", "doubt"),
        Outcome::Failed => say("FEHLER", "FAILED"),
        Outcome::Skipped => "–",
    }
}

/// `only` for a single check, otherwise all of them.
pub fn run(client: &Client, only: Option<&str>) -> Result<()> {
    let checks = match only {
        Some(name) => vec![Check::parse(name)?],
        None => Check::ALL.to_vec(),
    };
    let mut failed = 0;
    for (n, check) in checks.into_iter().enumerate() {
        // One that does not answer must not hide the others.
        let answer = match client.self_test(check.name()) {
            Ok(answer) => answer,
            Err(e) if e.is::<NotAllowed>() => return Err(e),
            Err(e) => Answer {
                id: check,
                outcome: Outcome::Failed,
                facts: format!("{e:#}"),
                reason: String::new(),
            },
        };
        if n == 0 {
            println!(
                "| {} | {} | {} |\n|---|---|---|",
                say("Prüfung", "Check"),
                say("Ergebnis", "Result"),
                say("Werte", "Values")
            );
        }
        failed += usize::from(answer.outcome == Outcome::Failed);
        let words: Vec<&str> = [answer.facts.as_str(), answer.reason.as_str()]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect();
        println!(
            "| {} | {} | {} |",
            title(check),
            mark(answer.outcome),
            words.join("; ").replace('|', "\\|").replace('\n', " ")
        );
        std::io::stdout().flush()?;
    }
    anyhow::ensure!(
        failed == 0,
        "{failed} {}",
        say("Prüfungen sind gescheitert", "checks have failed")
    );
    Ok(())
}
