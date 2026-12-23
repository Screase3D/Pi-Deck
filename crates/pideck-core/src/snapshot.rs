//! Readings as the clients see them. Sent as JSON over D-Bus.

use serde::{Deserialize, Serialize};

/// Raised when a field changes its meaning or disappears.
pub const SCHEMA: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub schema: u32,
    /// Milliseconds since the Unix epoch.
    pub time: u64,
    pub uptime_s: u64,
    pub cpu: Cpu,
    pub gpu_usage: Option<f32>,
    pub temp_c: Option<f32>,
    pub fan: Fan,
    pub power: Power,
    pub throttle: Option<Throttle>,
    pub memory: Memory,
    pub disk: Option<Disk>,
    pub ssd: Option<Ssd>,
    /// Active profile, see `Profile::name`.
    pub profile: String,
    pub simulated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cpu {
    /// Percent over all cores.
    pub usage: f32,
    pub cores: Vec<f32>,
    pub mhz: Option<u32>,
    /// Highest clock the active profile allows.
    pub limit_mhz: Option<u32>,
    /// Highest clock the board is configured for.
    pub max_mhz: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fan {
    pub present: bool,
    pub percent: Option<u8>,
    /// Missing if the fan has no tachometer wire.
    pub rpm: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Power {
    /// Measured at the input of the board.
    pub input_v: Option<f32>,
    pub cpu_w: Option<f32>,
    pub ram_w: Option<f32>,
    /// Everything else the power controller measures.
    pub board_w: Option<f32>,
    /// Estimate for display, USB and SSD.
    pub base_w: f32,
    pub total_w: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Throttle {
    pub under_voltage: bool,
    pub freq_capped: bool,
    pub throttled: bool,
    pub soft_limit: bool,
    /// The same conditions at any time since boot.
    pub under_voltage_seen: bool,
    pub freq_capped_seen: bool,
    pub throttled_seen: bool,
    pub soft_limit_seen: bool,
}

impl Throttle {
    pub fn from_bits(bits: u32) -> Self {
        let bit = |n: u32| bits & (1 << n) != 0;
        Self {
            under_voltage: bit(0),
            freq_capped: bit(1),
            throttled: bit(2),
            soft_limit: bit(3),
            under_voltage_seen: bit(16),
            freq_capped_seen: bit(17),
            throttled_seen: bit(18),
            soft_limit_seen: bit(19),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub total_mb: u32,
    pub used_mb: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Disk {
    pub total_gb: f32,
    pub free_gb: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ssd {
    pub model: String,
    pub temp_c: Option<f32>,
    /// PCIe generation of the current link.
    pub pcie_gen: Option<u8>,
}

/// One entry of the short history the graphs are drawn from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HistoryPoint {
    pub time: u64,
    pub cpu: f32,
    pub temp_c: Option<f32>,
    pub total_w: Option<f32>,
    pub input_v: Option<f32>,
}

/// Facts about the machine that do not change while it runs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    pub model: String,
    pub kernel: String,
    pub page_size: u32,
    pub has_fan: bool,
    pub has_clock_control: bool,
    pub has_power_sensor: bool,
    pub has_ssd: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_throttle_bits() {
        assert_eq!(Throttle::from_bits(0), Throttle::default());
        let t = Throttle::from_bits(0x50005);
        assert!(t.under_voltage && t.throttled && !t.freq_capped);
        assert!(t.under_voltage_seen && t.throttled_seen && !t.soft_limit_seen);
    }
}
