//! Settings the firmware reads at boot. Pi-Deck keeps them in one marked
//! block at the end of `config.txt` and never touches the rest of the file.
//!
//! New values are first written to `tryboot.txt`, a complete copy of the file
//! with the new block. The firmware uses it for exactly one start. What gets
//! confirmed afterwards is the same text that was tried.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Clock of the processor without any setting.
pub const STOCK_ARM_MHZ: u16 = 2400;
/// Clock of the 3D unit without any setting.
pub const STOCK_GPU_MHZ: u16 = 960;
pub const MAX_ARM_MHZ: u16 = 3200;
pub const MAX_GPU_MHZ: u16 = 1200;
/// More than this on top of the regular voltage is not worth the wear.
pub const MAX_VOLTAGE_MV: u8 = 60;

const BEGIN: &str = "# >>> Pi-Deck: written by pideckd, changes in here are lost";
const END: &str = "# <<< Pi-Deck";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct BootConfig {
    /// Highest clock of the processor. Nothing keeps the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arm_mhz: Option<u16>,
    /// Added to the voltage the firmware chooses.
    pub voltage_mv: u8,
    /// Highest clock of the 3D unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_mhz: Option<u16>,
    /// Runs the SSD at 8 instead of 5 GT/s.
    pub pcie_gen3: bool,
    /// 1.6 A for USB although the supply did not announce 5 A.
    pub usb_full_current: bool,
    /// Kernel with 4 KiB pages, some emulators need it.
    pub small_pages: bool,
}

impl BootConfig {
    pub fn is_stock(&self) -> bool {
        *self == Self::default()
    }

    /// Values equal to the default are left out, so that there is only one way
    /// to say "stock".
    pub fn normalized(mut self) -> Self {
        self.arm_mhz = self.arm_mhz.filter(|&mhz| mhz != STOCK_ARM_MHZ);
        self.gpu_mhz = self.gpu_mhz.filter(|&mhz| mhz != STOCK_GPU_MHZ);
        self
    }

    pub fn validate(&self) -> Result<()> {
        if let Some(mhz) = self.arm_mhz {
            if !(1500..=MAX_ARM_MHZ).contains(&mhz) || mhz % 25 != 0 {
                return Err(Error::invalid(format!(
                    "the processor clock must be 1500 to {MAX_ARM_MHZ} MHz in steps of 25"
                )));
            }
        }
        if let Some(mhz) = self.gpu_mhz {
            if !(500..=MAX_GPU_MHZ).contains(&mhz) || mhz % 10 != 0 {
                return Err(Error::invalid(format!(
                    "the GPU clock must be 500 to {MAX_GPU_MHZ} MHz in steps of 10"
                )));
            }
        }
        if self.voltage_mv > MAX_VOLTAGE_MV {
            return Err(Error::invalid(format!(
                "at most {MAX_VOLTAGE_MV} mV can be added"
            )));
        }
        Ok(())
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(mhz) = self.arm_mhz {
            lines.push(format!("arm_freq={mhz}"));
        }
        if self.voltage_mv > 0 {
            lines.push(format!(
                "over_voltage_delta={}",
                u32::from(self.voltage_mv) * 1000
            ));
        }
        if let Some(mhz) = self.gpu_mhz {
            lines.push(format!("v3d_freq={mhz}"));
        }
        if self.pcie_gen3 {
            lines.push("dtparam=pciex1_gen=3".into());
        }
        if self.usb_full_current {
            lines.push("usb_max_current_enable=1".into());
        }
        if self.small_pages {
            lines.push("kernel=kernel8.img".into());
        }
        lines
    }
}

/// Splits the file into the text before the block, the block and what follows.
/// A block without its end is treated as damaged and reaches to its last line
/// that Pi-Deck could have written.
fn split(text: &str) -> (Vec<&str>, Vec<&str>, Vec<&str>) {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| l.trim() == BEGIN) else {
        return (lines, Vec::new(), Vec::new());
    };
    let rest = &lines[start + 1..];
    let (length, skip) = match rest.iter().position(|l| l.trim() == END) {
        Some(end) => (end, 1),
        None => (rest.iter().take_while(|l| is_ours(l)).count(), 0),
    };
    (
        lines[..start].to_vec(),
        rest[..length].to_vec(),
        rest[length + skip..].to_vec(),
    )
}

const KEYS: [&str; 5] = [
    "arm_freq",
    "over_voltage_delta",
    "v3d_freq",
    "usb_max_current_enable",
    "kernel",
];

fn is_ours(line: &str) -> bool {
    let line = line.trim();
    line == "[all]"
        || line.starts_with("dtparam=pciex1_gen=")
        || line
            .split_once('=')
            .is_some_and(|(key, _)| KEYS.contains(&key.trim()))
}

/// The settings in the block of Pi-Deck.
pub fn parse(text: &str) -> BootConfig {
    let mut config = BootConfig::default();
    for line in split(text).1 {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "arm_freq" => config.arm_mhz = value.parse().ok(),
            "over_voltage_delta" => {
                config.voltage_mv = value
                    .parse::<u32>()
                    .map_or(0, |uv| (uv / 1000).min(255) as u8);
            }
            "v3d_freq" => config.gpu_mhz = value.parse().ok(),
            "dtparam" => config.pcie_gen3 |= value == "pciex1_gen=3",
            "usb_max_current_enable" => config.usb_full_current = value == "1",
            "kernel" => config.small_pages = value == "kernel8.img",
            _ => {}
        }
    }
    config.normalized()
}

/// Names of settings outside of the block that Pi-Deck would override.
pub fn foreign(text: &str) -> Vec<String> {
    let (before, _, after) = split(text);
    let mut found = Vec::new();
    for line in before.iter().chain(&after) {
        let line = line.trim();
        if line.starts_with('#') || line == "[all]" || !is_ours(line) {
            continue;
        }
        let name = match line.split_once('=') {
            Some(("dtparam", value)) => value.split('=').next().unwrap_or_default(),
            Some((key, _)) => key.trim(),
            None => continue,
        };
        if !found.iter().any(|f| f == name) {
            found.push(name.to_owned());
        }
    }
    found
}

/// The file with the block replaced. The block ends the file and is framed by
/// `[all]`, because the text before it may end in a section for another board
/// and other tools like to append lines.
pub fn merge(text: &str, config: &BootConfig) -> String {
    let (mut before, _, after) = split(text);
    before.extend(after);
    while before.last().is_some_and(|l| l.trim().is_empty()) {
        before.pop();
    }
    let mut out = before.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    let lines = config.normalized().lines();
    if !lines.is_empty() {
        out.push('\n');
        for line in [BEGIN, "[all]"]
            .into_iter()
            .chain(lines.iter().map(String::as_str))
            .chain(["[all]", END])
        {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: &str = "# For more options see http://rptl.io/configtxt\n\
        dtparam=audio=on\n\n[cm5]\ndtoverlay=dwc2,dr_mode=host\n\n[all]\narm_freq=2500\n\n";

    fn tuned() -> BootConfig {
        BootConfig {
            arm_mhz: Some(2800),
            voltage_mv: 30,
            gpu_mhz: Some(1000),
            pcie_gen3: true,
            usb_full_current: true,
            small_pages: true,
        }
    }

    #[test]
    fn writes_and_reads_the_block() {
        let text = merge(ORIGINAL, &tuned());
        assert!(text.starts_with(ORIGINAL.trim_end()));
        for line in [
            "arm_freq=2800",
            "over_voltage_delta=30000",
            "v3d_freq=1000",
            "dtparam=pciex1_gen=3",
            "usb_max_current_enable=1",
            "kernel=kernel8.img",
        ] {
            assert_eq!(text.lines().filter(|l| *l == line).count(), 1, "{line}");
        }
        assert!(
            text.lines().all(|l| l.len() <= 98),
            "the firmware cuts longer lines"
        );
        assert_eq!(parse(&text), tuned());
        // A second time changes nothing.
        assert_eq!(merge(&text, &tuned()), text);
    }

    #[test]
    fn stock_leaves_no_trace() {
        let text = merge(ORIGINAL, &tuned());
        let back = merge(&text, &BootConfig::default());
        assert_eq!(back.trim_end(), ORIGINAL.trim_end());
        assert!(parse(&back).is_stock());
    }

    #[test]
    fn keeps_lines_that_were_added_behind_the_block() {
        let mut text = merge(ORIGINAL, &tuned());
        text.push_str("dtoverlay=imx219\n");
        let text = merge(&text, &BootConfig::default());
        assert!(text.contains("dtoverlay=imx219"));
        assert!(!text.contains("2800"));
    }

    #[test]
    fn repairs_a_block_without_end() {
        let text = merge(ORIGINAL, &tuned()).replace(END, "dtoverlay=mine");
        let text = merge(&text, &BootConfig::default());
        assert!(text.contains("dtoverlay=mine"));
        assert!(!text.contains("arm_freq=2800") && !text.contains(BEGIN));
        assert!(text.contains("arm_freq=2500"));
    }

    #[test]
    fn names_settings_of_others() {
        assert_eq!(foreign(ORIGINAL), ["arm_freq"]);
        let text = format!("#kernel=x\ndtparam=pciex1_gen=3\n{ORIGINAL}");
        assert_eq!(foreign(&merge(&text, &tuned())), ["pciex1_gen", "arm_freq"]);
        assert!(foreign("").is_empty());
    }

    #[test]
    fn refuses_dangerous_values() {
        let with = |f: fn(&mut BootConfig)| {
            let mut c = BootConfig::default();
            f(&mut c);
            c.validate()
        };
        assert!(tuned().validate().is_ok());
        assert!(with(|c| c.arm_mhz = Some(3300)).is_err());
        assert!(with(|c| c.arm_mhz = Some(600)).is_err());
        assert!(with(|c| c.arm_mhz = Some(2810)).is_err());
        assert!(with(|c| c.gpu_mhz = Some(1300)).is_err());
        assert!(with(|c| c.voltage_mv = 61).is_err());
    }

    #[test]
    fn stock_values_count_as_nothing() {
        let c = BootConfig {
            arm_mhz: Some(STOCK_ARM_MHZ),
            gpu_mhz: Some(STOCK_GPU_MHZ),
            ..Default::default()
        };
        assert!(c.normalized().is_stock());
    }
}
