//! Settings the firmware reads at boot. Pi-Deck keeps them in one marked
//! block at the end of `config.txt` and never touches the rest of the file.
//! What the user wrote there before counts as the starting point.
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

    /// Lines that turn the settings the user wrote into the file into these.
    /// The last line for a setting counts, so a regular value is only written
    /// where it has to overrule another one.
    fn lines(&self, own: &Self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.arm_mhz != own.arm_mhz {
            let mhz = self.arm_mhz.unwrap_or(STOCK_ARM_MHZ);
            lines.push(format!("arm_freq={mhz}"));
        }
        if self.voltage_mv != own.voltage_mv {
            let microvolts = u32::from(self.voltage_mv) * 1000;
            lines.push(format!("over_voltage_delta={microvolts}"));
        }
        if self.gpu_mhz != own.gpu_mhz {
            let mhz = self.gpu_mhz.unwrap_or(STOCK_GPU_MHZ);
            lines.push(format!("v3d_freq={mhz}"));
        }
        if self.pcie_gen3 != own.pcie_gen3 {
            let generation = if self.pcie_gen3 { 3 } else { 2 };
            lines.push(format!("dtparam=pciex1_gen={generation}"));
        }
        if self.usb_full_current != own.usb_full_current {
            let on = u8::from(self.usb_full_current);
            lines.push(format!("usb_max_current_enable={on}"));
        }
        if self.small_pages != own.small_pages {
            let kernel = if self.small_pages {
                SMALL_PAGES
            } else {
                "kernel_2712.img"
            };
            lines.push(format!("kernel={kernel}"));
        }
        lines
    }

    fn take(&mut self, line: &str) {
        let Some((key, value)) = line.trim().split_once('=') else {
            return;
        };
        let value = value.trim();
        match key.trim() {
            "arm_freq" => self.arm_mhz = value.parse().ok(),
            "over_voltage_delta" => {
                self.voltage_mv = value
                    .parse::<u32>()
                    .map_or(0, |uv| (uv / 1000).min(255) as u8);
            }
            // The first one sets the clock of all parts of the GPU.
            "gpu_freq" | "v3d_freq" => self.gpu_mhz = value.parse().ok(),
            "dtparam" if value.starts_with("pciex1_gen=") => {
                self.pcie_gen3 = value == "pciex1_gen=3";
            }
            "usb_max_current_enable" => self.usb_full_current = value == "1",
            "kernel" => self.small_pages = value == SMALL_PAGES,
            _ => {}
        }
    }
}

const SMALL_PAGES: &str = "kernel8.img";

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

/// Lines that count on a Pi 5. Sections for other boards are left out.
fn effective<'a>(lines: impl IntoIterator<Item = &'a str>) -> impl Iterator<Item = &'a str> {
    let mut counts = true;
    lines.into_iter().map(str::trim).filter(move |line| {
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            counts = matches!(section, "all" | "pi5");
            return false;
        }
        counts && !line.starts_with('#')
    })
}

/// What the user has written outside of the block.
fn own(text: &str) -> BootConfig {
    let (before, _, after) = split(text);
    let mut config = BootConfig::default();
    effective(before.into_iter().chain(after)).for_each(|l| config.take(l));
    config.normalized()
}

/// The settings the next start uses, own lines of the user included.
pub fn parse(text: &str) -> BootConfig {
    let mut config = own(text);
    effective(split(text).1).for_each(|l| config.take(l));
    config.normalized()
}

/// Settings outside of the block that have to do with clock and voltage.
pub fn foreign(text: &str) -> Vec<String> {
    const RELATED: [&str; 6] = [
        "gpu_freq",
        "core_freq",
        "over_voltage",
        "arm_boost",
        "force_turbo",
        "arm_freq_min",
    ];
    let (before, _, after) = split(text);
    let mut found = Vec::new();
    for line in effective(before.into_iter().chain(after)) {
        let name = match line.split_once('=') {
            Some(("dtparam", value)) if is_ours(line) => value.split('=').next().unwrap_or(value),
            Some((key, _)) if is_ours(line) || RELATED.contains(&key.trim()) => key.trim(),
            _ => continue,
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
    let lines = config.normalized().lines(&own(text));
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
        assert!(parse(&back).is_stock());
        // Only the clock the user had set has to be overruled.
        assert_eq!(
            back.lines().filter(|l| l.starts_with("arm_freq")).count(),
            2
        );
        assert!(!back.contains("over_voltage") && !back.contains("v3d_freq"));
        let plain = ORIGINAL.replace("arm_freq=2500\n", "");
        let back = merge(&merge(&plain, &tuned()), &BootConfig::default());
        assert_eq!(back.trim_end(), plain.trim_end());
    }

    #[test]
    fn starts_from_what_the_user_wrote() {
        // From a real deck.
        let text = "dtparam=audio=on\n[pi4]\narm_boost=1\narm_freq=1900\n[all]\n\
            arm_freq=2800\nover_voltage_delta=35000\ngpu_freq=900\n#arm_freq=3000\n";
        let own = BootConfig {
            arm_mhz: Some(2800),
            voltage_mv: 35,
            gpu_mhz: Some(900),
            ..Default::default()
        };
        assert_eq!(parse(text), own);
        assert_eq!(
            foreign(text),
            ["arm_freq", "over_voltage_delta", "gpu_freq"]
        );
        // Nothing to write as long as nothing changes.
        assert_eq!(merge(text, &own), text);
        let calmer = BootConfig {
            arm_mhz: Some(2600),
            gpu_mhz: None,
            ..own
        };
        let changed = merge(text, &calmer);
        assert_eq!(parse(&changed), calmer);
        assert!(changed.starts_with(text) && changed.contains("v3d_freq=960"));
        assert!(!changed.contains("delta=0"));
        assert_eq!(merge(&changed, &own), text);
        assert!(parse(&merge(text, &BootConfig::default())).is_stock());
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
        assert!(!text.contains("arm_freq=2800"));
        assert!(text.contains("arm_freq=2500") && parse(&text).is_stock());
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
