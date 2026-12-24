//! Settings that survive a reboot, in one small JSON file.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::assistant::Level;
use crate::health::Severity;
use crate::share::Share;
use crate::update::Channel;
use crate::{Error, FanSetting, Profile, Result};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub profile: Profile,
    pub fan: FanSetting,
    pub base_watts: f32,
    pub update_channel: Channel,
    /// Look for updates once a day.
    pub update_check: bool,
    /// What the assistant may do, and the user who said so.
    pub assistant: Level,
    pub assistant_user: Option<u32>,
    /// Degrees from which on the deck warns, 0 for never.
    pub warn_temp: u8,
    /// Findings the user does not want to see, up to this severity.
    pub hidden: BTreeMap<String, Severity>,
    /// Shared folders of other computers.
    pub shares: Vec<Share>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profile: Profile::Balanced,
            fan: FanSetting::FollowProfile,
            // A 7 inch display with touch and one NVMe SSD.
            base_watts: 4.0,
            update_channel: Channel::Stable,
            update_check: true,
            assistant: Level::default(),
            assistant_user: None,
            warn_temp: 80,
            hidden: BTreeMap::new(),
            shares: Vec::new(),
        }
    }
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("settings.json"),
        }
    }

    /// A missing file means defaults. A damaged one is kept aside, because a
    /// daemon that refuses to start would leave the fan alone.
    pub fn load(&self) -> Config {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!("{}: {e}", self.path.display());
                }
                return Config::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            tracing::warn!("{} is damaged, using defaults: {e}", self.path.display());
            let _ = fs::rename(&self.path, self.path.with_extension("damaged"));
            Config::default()
        })
    }

    pub fn save(&self, config: &Config) -> Result<()> {
        write_atomically(&self.path, serde_json::to_string_pretty(config)?.as_bytes())
    }
}

/// Replaces a file so that a power cut leaves either the old or the new
/// content, never a mixture.
pub fn write_atomically(path: &Path, content: &[u8]) -> Result<()> {
    let temporary = path.with_extension("new");
    let write = || -> std::io::Result<()> {
        let mut file = File::create(&temporary)?;
        file.write_all(content)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        if let Some(directory) = path.parent() {
            File::open(directory)?.sync_all()?;
        }
        Ok(())
    };
    write().map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        assert_eq!(store.load(), Config::default());
        let config = Config {
            profile: Profile::Turbo,
            base_watts: 3.2,
            ..Config::default()
        };
        store.save(&config).unwrap();
        assert_eq!(store.load(), config);
    }

    #[test]
    fn damaged_file_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("settings.json"), "{\"profile\":").unwrap();
        let store = Store::new(dir.path());
        assert_eq!(store.load(), Config::default());
        assert!(dir.path().join("settings.damaged").exists());
    }

    #[test]
    fn unknown_and_missing_fields_are_fine() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("settings.json"),
            r#"{"profile":"quiet","from_the_future":1}"#,
        )
        .unwrap();
        assert_eq!(Store::new(dir.path()).load().profile, Profile::Quiet);
    }
}
