//! Notices when the deck gets too hot or the voltage drops, and remembers it,
//! because nobody looks at the monitor while playing.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::snapshot::Throttle;
use crate::store::write_atomically;

/// Seconds the temperature has to stay over the limit.
const HOT_TICKS: u8 = 5;
/// Degrees below the limit before the next warning can come.
const COOL_DOWN: f32 = 6.0;
const KEPT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlertKind {
    Hot,
    UnderVoltage,
    Throttled,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    /// Milliseconds since the Unix epoch.
    pub time: u64,
    pub kind: AlertKind,
    pub temp_c: Option<f32>,
}

pub struct Alerts {
    path: PathBuf,
    past: VecDeque<Alert>,
    fresh: Vec<Alert>,
    hot_ticks: u8,
    hot: bool,
    before: Option<Throttle>,
}

impl Alerts {
    pub fn open(directory: &Path) -> Self {
        let path = directory.join("alerts.json");
        let past = std::fs::read(&path)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            past,
            fresh: Vec::new(),
            hot_ticks: 0,
            hot: false,
            before: None,
        }
    }

    /// `limit` in degrees, 0 for no warning.
    pub fn tick(&mut self, time: u64, limit: u8, temp: Option<f32>, throttle: Option<Throttle>) {
        let mut found = Vec::new();
        let limit = f32::from(limit);
        if let Some(temp) = temp.filter(|_| limit > 0.0) {
            self.hot_ticks = if temp >= limit {
                self.hot_ticks.saturating_add(1)
            } else {
                0
            };
            if self.hot_ticks >= HOT_TICKS && !self.hot {
                self.hot = true;
                found.push(AlertKind::Hot);
            } else if temp < limit - COOL_DOWN {
                self.hot = false;
            }
        }
        if let Some(now) = throttle {
            // The firmware also remembers what happened between two readings.
            // What it remembers at the start may be old.
            let before = self.before.unwrap_or(now);
            if (now.under_voltage && !before.under_voltage)
                || (now.under_voltage_seen && !before.under_voltage_seen)
            {
                found.push(AlertKind::UnderVoltage);
            }
            if (now.throttled && !before.throttled)
                || (now.throttled_seen && !before.throttled_seen)
            {
                found.push(AlertKind::Throttled);
            }
            self.before = Some(now);
        }
        if found.is_empty() {
            return;
        }
        for kind in found {
            let alert = Alert {
                time,
                kind,
                temp_c: temp,
            };
            if self.past.len() == KEPT {
                self.past.pop_front();
            }
            self.past.push_back(alert);
            self.fresh.push(alert);
        }
        let saved = serde_json::to_vec(&self.past)
            .map_err(crate::Error::from)
            .and_then(|text| write_atomically(&self.path, &text));
        if let Err(e) = saved {
            tracing::warn!("cannot save the alerts: {e}");
        }
    }

    /// Oldest first.
    pub fn past(&self) -> impl Iterator<Item = &Alert> {
        self.past.iter()
    }

    /// Alerts since the last call.
    pub fn take(&mut self) -> Vec<Alert> {
        std::mem::take(&mut self.fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(alerts: &mut Alerts) -> Vec<AlertKind> {
        alerts.take().into_iter().map(|a| a.kind).collect()
    }

    #[test]
    fn warns_once_per_heat() {
        let dir = tempfile::tempdir().unwrap();
        let mut alerts = Alerts::open(dir.path());
        for _ in 0..4 {
            alerts.tick(1, 80, Some(82.0), None);
        }
        assert!(kinds(&mut alerts).is_empty(), "a short peak is fine");
        for _ in 0..20 {
            alerts.tick(2, 80, Some(81.0), None);
        }
        assert_eq!(kinds(&mut alerts), [AlertKind::Hot]);
        // Swinging around the limit is still the same heat.
        for temp in [79.0, 81.0].repeat(10) {
            alerts.tick(3, 80, Some(temp), None);
        }
        alerts.tick(4, 80, Some(70.0), None);
        for _ in 0..6 {
            alerts.tick(5, 80, Some(85.0), None);
        }
        assert_eq!(kinds(&mut alerts), [AlertKind::Hot]);
        for _ in 0..20 {
            alerts.tick(6, 0, Some(95.0), None);
        }
        assert!(kinds(&mut alerts).is_empty(), "switched off");
        assert_eq!(Alerts::open(dir.path()).past().count(), 2);
    }

    #[test]
    fn notices_short_drops_of_the_voltage() {
        let dir = tempfile::tempdir().unwrap();
        let mut alerts = Alerts::open(dir.path());
        let bits = |b| Some(Throttle::from_bits(b));
        // Already there when the daemon started.
        alerts.tick(1, 80, None, bits(0x50000));
        assert!(kinds(&mut alerts).is_empty());
        let mut alerts = Alerts::open(dir.path());
        alerts.tick(1, 80, None, bits(0));
        alerts.tick(2, 80, None, bits(0x10000));
        assert_eq!(kinds(&mut alerts), [AlertKind::UnderVoltage]);
        alerts.tick(3, 80, None, bits(0x10001));
        alerts.tick(4, 80, None, bits(0x10001));
        assert_eq!(kinds(&mut alerts), [AlertKind::UnderVoltage]);
    }
}
