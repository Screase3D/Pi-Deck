//! Everything Pi-Deck knows that does not depend on D-Bus: data types, rules,
//! access to the hardware and its simulation.

pub mod alert;
pub mod assistant;
pub mod board;
pub mod boot;
pub mod catalog;
pub mod curve;
pub mod engine;
pub mod health;
pub mod host;
pub mod journal;
pub mod pi;
pub mod pi_boot;
pub mod power;
pub mod profile;
pub mod programs;
pub mod redact;
pub mod selftest;
pub mod services;
pub mod setting;
pub mod share;
pub mod sim;
pub mod snapshot;
pub mod store;
pub mod stress;
pub mod trial;
pub mod tuner;
pub mod tweak;
pub mod update;

mod error;

pub use curve::{CurvePoint, FanCurve};
pub use error::{Error, Result};
pub use profile::Profile;
pub use setting::{FanSetting, Setting};
pub use snapshot::Snapshot;

/// Well-known D-Bus name of the daemon.
pub const BUS_NAME: &str = "io.github.screase3d.PiDeck1";
/// Object path that carries every interface of the daemon.
pub const OBJECT_PATH: &str = "/io/github/screase3d/PiDeck1";
/// Version of the running build.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
