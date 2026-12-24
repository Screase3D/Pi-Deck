//! Which levels the picture has on its way through the HDMI cable. Televisions
//! expect 16 to 235, computer screens 0 to 255. If the screen and the deck do
//! not agree, everything looks washed out or black swallows the dark parts.
//!
//! The card keeps the choice until the next start, so it is made again right
//! before the compositor takes over.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::card::{Card, cards};
use crate::input::own_file;

/// What the kernel calls the setting.
const PROPERTY: &str = "Broadcast RGB";
const FILE: &str = "range.json";
/// The login screen may need a moment to let go of the screen.
const ATTEMPTS: u32 = 15;
const PAUSE: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Range {
    /// As the resolution suggests.
    #[default]
    Automatic,
    Full,
    Limited,
}

impl Range {
    /// `Automatic`, `Full` or `Limited 16:235`.
    fn from_kernel(name: &str) -> Option<Self> {
        match name.split_whitespace().next()? {
            "Automatic" => Some(Self::Automatic),
            "Full" => Some(Self::Full),
            "Limited" => Some(Self::Limited),
            _ => None,
        }
    }
}

/// What the screen gets now. Nothing if that cannot be chosen here.
pub fn now() -> Option<Range> {
    cards().iter().find_map(|path| {
        let settings = Card::open(path).ok()?.settings(PROPERTY).ok()?;
        settings.iter().find_map(|s| {
            let (name, _) = s.choices.iter().find(|(_, v)| *v == s.now)?;
            Range::from_kernel(name)
        })
    })
}

fn stored() -> Option<Range> {
    let text = std::fs::read_to_string(own_file(FILE)?).ok()?;
    serde_json::from_str(&text).ok()
}

fn choose(card: &Card, range: Range) -> Result<()> {
    card.choose(PROPERTY, |name| Range::from_kernel(name) == Some(range))
}

/// At once if possible, and for the next time the session starts.
pub fn set(range: Range) -> Result<()> {
    keep(range)?;
    if let Err(e) = Card::borrow().and_then(|card| choose(&card, range)) {
        eprintln!("the levels change with the next start: {e:#}");
    }
    Ok(())
}

fn keep(range: Range) -> Result<()> {
    let file = own_file(FILE).context("no home directory")?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, serde_json::to_string(&range)?)?;
    Ok(())
}

/// What the user has chosen, if anything.
pub fn wanted() -> Range {
    stored().unwrap_or_default()
}

/// Right before the compositor starts.
pub fn prepare() -> Result<()> {
    // Without a choice, nothing is touched at all.
    let Some(range) = stored() else {
        return Ok(());
    };
    if now().is_none_or(|n| n == range) {
        return Ok(());
    }
    for attempt in 1.. {
        // Whoever opens the card first owns it until the file is closed.
        let result = cards().iter().try_for_each(|path| {
            let Ok(card) = Card::open(path) else {
                return Ok(());
            };
            if card.settings(PROPERTY).map_or(true, |s| s.is_empty()) {
                return Ok(());
            }
            choose(&card, range)
        });
        match result {
            Ok(()) => return Ok(()),
            Err(e) if attempt >= ATTEMPTS => bail!("{e:#}"),
            Err(_) => std::thread::sleep(PAUSE),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_names_of_the_kernel() {
        let names = ["Automatic", "Full", "Limited 16:235", "Something"].map(Range::from_kernel);
        assert_eq!(
            names,
            [
                Some(Range::Automatic),
                Some(Range::Full),
                Some(Range::Limited),
                None
            ]
        );
        assert_eq!(serde_json::to_string(&Range::Full).unwrap(), r#""full""#);
    }

    /// Needs a screen nobody uses. `link-status` is there on every card and
    /// `Good` changes nothing, so the way to the kernel can be tried anywhere.
    #[test]
    #[ignore = "needs a graphics card"]
    fn the_kernel_takes_a_value() {
        let mut tried = 0;
        for path in cards() {
            let card = Card::open(&path).unwrap();
            for one in card.settings("link-status").unwrap_or_default() {
                let good = one.choices.iter().find(|(n, _)| n == "Good").unwrap();
                drm::control::Device::set_property(&card, one.connector, one.property, good.1)
                    .unwrap();
                tried += 1;
            }
        }
        assert!(tried > 0);
    }
}
