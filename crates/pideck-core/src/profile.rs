//! Performance profiles. They only limit the clock below the configured
//! maximum, so switching never needs a reboot.

use serde::{Deserialize, Serialize};

use crate::{Error, FanCurve, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Quiet,
    Balanced,
    Turbo,
}

impl Profile {
    pub const ALL: [Self; 3] = [Self::Quiet, Self::Balanced, Self::Turbo];

    pub fn name(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Balanced => "balanced",
            Self::Turbo => "turbo",
        }
    }

    pub fn parse(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.name() == name)
            .ok_or_else(|| Error::invalid(format!("unknown profile: {name}")))
    }

    /// Highest clock this profile allows, within what the kernel offers.
    pub fn limit_khz(self, range: ClockRange) -> u32 {
        /// Stock clock of the Raspberry Pi 5.
        const STOCK_KHZ: u32 = 2_400_000;
        let wanted = match self {
            Self::Quiet => 1_800_000,
            Self::Balanced => STOCK_KHZ,
            Self::Turbo => range.max_khz,
        };
        wanted.clamp(range.min_khz, range.max_khz)
    }

    /// Governors in order of preference. The first one available wins.
    pub fn governors(self) -> &'static [&'static str] {
        match self {
            Self::Quiet | Self::Balanced => &["ondemand", "schedutil"],
            Self::Turbo => &["performance", "schedutil", "ondemand"],
        }
    }

    /// Curve used while the fan follows the profile.
    pub fn curve(self) -> FanCurve {
        match self {
            Self::Quiet => FanCurve::quiet(),
            Self::Balanced => FanCurve::normal(),
            Self::Turbo => FanCurve::cool(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockRange {
    pub min_khz: u32,
    pub max_khz: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    const STOCK: ClockRange = ClockRange {
        min_khz: 1_500_000,
        max_khz: 2_400_000,
    };
    const TUNED: ClockRange = ClockRange {
        min_khz: 1_500_000,
        max_khz: 2_800_000,
    };

    #[test]
    fn limits_stay_inside_the_range() {
        assert_eq!(Profile::Quiet.limit_khz(STOCK), 1_800_000);
        assert_eq!(Profile::Turbo.limit_khz(STOCK), 2_400_000);
        assert_eq!(Profile::Balanced.limit_khz(TUNED), 2_400_000);
        assert_eq!(Profile::Turbo.limit_khz(TUNED), 2_800_000);
        let slow = ClockRange {
            min_khz: 600_000,
            max_khz: 1_200_000,
        };
        assert_eq!(Profile::Quiet.limit_khz(slow), 1_200_000);
    }

    #[test]
    fn names_round_trip() {
        for p in Profile::ALL {
            assert_eq!(Profile::parse(p.name()).unwrap(), p);
        }
        assert!(Profile::parse("ludicrous").is_err());
    }
}
