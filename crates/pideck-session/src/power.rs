//! The power button. Without us, logind switches the deck off at once.

use std::process::Command;

use anyhow::{Context, Result};
use zbus::blocking::Connection;
use zbus::zvariant::OwnedFd;

/// Asks logind to leave the button alone as long as the answer is kept. The
/// compositor sees the button as a key and calls [`pressed`].
pub fn keep_the_key() -> Result<OwnedFd> {
    let bus = Connection::system().context("system bus")?;
    let answer = bus.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "Inhibit",
        &(
            "handle-power-key",
            "Pi-Deck",
            "asks what to do first",
            "block",
        ),
    )?;
    Ok(answer.body().deserialize()?)
}

/// Lets the interface ask. The button has to work even if the interface does
/// not answer any more.
pub fn pressed() -> Result<()> {
    if let Err(e) = crate::call("Power") {
        eprintln!("switching off without asking: {e:#}");
        Command::new("systemctl").arg("poweroff").status()?;
    }
    Ok(())
}
