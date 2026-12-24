//! The graphics card itself, for the few things the compositor does not know
//! about: the levels on the HDMI cable and the colour matrix.
//!
//! The kernel only listens to whoever owns the screen. Before the compositor
//! starts, that is whoever opens the card first. Afterwards it is the
//! compositor, which runs as the same user, so its open file can be borrowed.

use std::fs::{File, OpenOptions};
use std::os::fd::{AsFd, BorrowedFd};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use drm::control::property::{self, Value, ValueType};
use drm::control::{Device as Control, ResourceHandle, connector};
use rustix::process::{Pid, PidfdFlags, PidfdGetfdFlags, pidfd_getfd, pidfd_open};

const MATRIX: &str = "CTM";

pub struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl Control for Card {}

/// Something that can be chosen from a list, at one plug.
pub struct Setting {
    pub connector: connector::Handle,
    pub property: property::Handle,
    pub now: u64,
    pub choices: Vec<(String, u64)>,
}

impl Card {
    pub fn open(path: &Path) -> Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path);
        Ok(Self(file.with_context(|| path.display().to_string())?))
    }

    /// The one the compositor has open.
    pub fn borrow() -> Result<Self> {
        let pid: i32 = std::env::var("LABWC_PID")
            .context("the compositor does not say who it is")?
            .parse()?;
        let process = pidfd_open(
            Pid::from_raw(pid).context("no process")?,
            PidfdFlags::empty(),
        )?;
        for entry in std::fs::read_dir(format!("/proc/{pid}/fd"))?.flatten() {
            let card = std::fs::read_link(entry.path())
                .is_ok_and(|to| to.to_string_lossy().starts_with("/dev/dri/card"));
            let number = entry.file_name().to_string_lossy().parse();
            if let (true, Ok(number)) = (card, number) {
                let file = pidfd_getfd(&process, number, PidfdGetfdFlags::empty())?;
                return Ok(Self(file.into()));
            }
        }
        bail!("the compositor has no graphics card open")
    }

    fn property<T: ResourceHandle>(
        &self,
        of: T,
        name: &str,
    ) -> std::io::Result<Option<(property::Info, u64)>> {
        for (&handle, &now) in &self.get_properties(of)? {
            let info = self.get_property(handle)?;
            if info.name().to_str() == Ok(name) {
                return Ok(Some((info, now)));
            }
        }
        Ok(None)
    }

    /// Where a screen is plugged in and `name` can be chosen.
    pub fn settings(&self, name: &str) -> Result<Vec<Setting>> {
        let mut found = Vec::new();
        for &connector in self.resource_handles()?.connectors() {
            let connected = self
                .get_connector(connector, false)
                .is_ok_and(|c| c.state() == connector::State::Connected);
            if !connected {
                continue;
            }
            if let Some((info, now)) = self.property(connector, name)? {
                if let ValueType::Enum(values) = info.value_type() {
                    let (raw, named) = values.values();
                    let names = named.iter().map(|n| n.name().to_string_lossy());
                    found.push(Setting {
                        connector,
                        property: info.handle(),
                        now,
                        choices: names.map(String::from).zip(raw.iter().copied()).collect(),
                    });
                }
            }
        }
        Ok(found)
    }

    /// Sets `name` to the first value that `fits`, wherever it is another one.
    pub fn choose(&self, name: &str, fits: impl Fn(&str) -> bool) -> Result<()> {
        for one in self.settings(name)? {
            let value = one.choices.iter().find(|(n, _)| fits(n)).map(|(_, v)| *v);
            if let Some(value) = value.filter(|v| *v != one.now) {
                self.set_property(one.connector, one.property, value)?;
            }
        }
        Ok(())
    }

    /// Whether colours can be mixed on their way to the screen.
    pub fn mixes(&self) -> bool {
        self.resource_handles().is_ok_and(|r| {
            r.crtcs()
                .iter()
                .any(|crtc| self.property(*crtc, MATRIX).is_ok_and(|p| p.is_some()))
        })
    }

    /// How much of red, green and blue goes into each of them. Nothing leaves
    /// the colours alone.
    pub fn mix(&self, matrix: Option<&Matrix>) -> Result<()> {
        let blob = matrix
            .map(|m| self.create_property_blob(&kernel_matrix(m)))
            .transpose()?;
        let value = match blob {
            Some(Value::Blob(id)) => id,
            _ => 0,
        };
        let mut result = Err(anyhow::anyhow!("no colour matrix here"));
        for &crtc in self.resource_handles()?.crtcs() {
            if let Some((info, _)) = self.property(crtc, MATRIX)? {
                // One of several is enough, not all of them have a screen.
                let set = self.set_property(crtc, info.handle(), value);
                if set.is_ok() || result.is_err() {
                    result = set.map_err(anyhow::Error::from);
                }
            }
        }
        if value != 0 {
            // The card keeps what it uses.
            let _ = self.destroy_property_blob(value);
        }
        result
    }
}

pub type Matrix = [[f64; 3]; 3];

/// 32 bits before and after the point, with the sign in front.
fn kernel_matrix(matrix: &Matrix) -> [u64; 9] {
    let mut raw = [0; 9];
    for (to, from) in raw.iter_mut().zip(matrix.iter().flatten()) {
        let share = (from.abs() * 2f64.powi(32)).round() as u64;
        *to = share | if *from < 0.0 { 1 << 63 } else { 0 };
    }
    raw
}

/// Graphics cards that drive screens. The Pi has more than one.
pub fn cards() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir("/dev/dri")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("card"))
        .map(|e| e.path())
        .collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_shares_the_way_the_kernel_reads_them() {
        let raw = kernel_matrix(&[[1.0, -0.5, 0.0], [0.0; 3], [0.0, 0.0, 1.25]]);
        assert_eq!(raw[0], 1 << 32);
        assert_eq!(raw[1], (1 << 31) | (1 << 63));
        assert_eq!((raw[2], raw[8]), (0, (1 << 32) + (1 << 30)));
    }

    /// The curves of a test card (`modprobe vkms`) stand in for the matrix,
    /// which only real hardware has.
    #[test]
    #[ignore = "needs a compositor with a graphics card, see LABWC_PID"]
    fn the_compositor_lends_its_card() {
        let card = Card::borrow().unwrap();
        let crtc = card.resource_handles().unwrap().crtcs()[0];
        let (info, before) = card.property(crtc, "GAMMA_LUT").unwrap().unwrap();
        let Value::Blob(blob) = card.create_property_blob(&[[7_u16; 4]; 256]).unwrap() else {
            panic!("not a blob")
        };
        card.set_property(crtc, info.handle(), blob).unwrap();
        let now = card.property(crtc, "GAMMA_LUT").unwrap().unwrap().1;
        assert_eq!(
            card.get_property_blob(now).unwrap(),
            7_u16.to_ne_bytes().repeat(1024)
        );
        card.set_property(crtc, info.handle(), before).unwrap();
    }
}
