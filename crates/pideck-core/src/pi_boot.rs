//! `config.txt` of a real Raspberry Pi and the stress test in a process of
//! its own.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::board::{BootDevice, StressProgress, StressRunner};
use crate::boot::BootConfig;
use crate::store::write_atomically;
use crate::{Error, Result};

/// Kept once, before Pi-Deck changes the file for the first time.
const ORIGINAL: &str = "config.txt.before-pideck";

pub struct FirmwareFiles {
    root: PathBuf,
    /// Directory with `config.txt`, if this is a Raspberry Pi 5.
    directory: Option<PathBuf>,
}

impl FirmwareFiles {
    pub fn find(root: &Path) -> Self {
        // Other models use other keys for the same things.
        let is_pi5 = fs::read_to_string(root.join("proc/device-tree/model"))
            .is_ok_and(|m| m.contains("Pi 5") || m.contains("Compute Module 5"));
        // Without the bootloader properties there would be no trial start.
        let has_flag = root.join("proc/device-tree/chosen/bootloader").is_dir();
        let directory = Some(root.join("boot/firmware"))
            .filter(|d| is_pi5 && has_flag && d.join("config.txt").is_file());
        Self {
            root: root.into(),
            directory,
        }
    }

    fn file(&self, name: &str) -> Result<PathBuf> {
        self.directory
            .as_ref()
            .map(|d| d.join(name))
            .ok_or_else(|| Error::Unsupported("no config.txt was found".into()))
    }
}

impl BootDevice for FirmwareFiles {
    fn available(&self) -> bool {
        self.directory.is_some()
    }

    fn config(&self) -> Result<String> {
        let path = self.file("config.txt")?;
        fs::read_to_string(&path).map_err(|e| Error::io(&path, e))
    }

    fn save_config(&mut self, text: &str) -> Result<()> {
        let path = self.file("config.txt")?;
        let original = self.file(ORIGINAL)?;
        if !original.exists() {
            write_atomically(&original, self.config()?.as_bytes())?;
        }
        write_atomically(&path, text.as_bytes())
    }

    fn save_trial(&mut self, text: &str) -> Result<()> {
        write_atomically(&self.file("tryboot.txt")?, text.as_bytes())
    }

    fn remove_trial(&mut self) -> Result<()> {
        let path = self.file("tryboot.txt")?;
        match fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(&path, e)),
            _ => Ok(()),
        }
    }

    fn is_trial(&self) -> bool {
        // A big-endian number, like everything in the device tree.
        fs::read(self.root.join("proc/device-tree/chosen/bootloader/tryboot"))
            .is_ok_and(|bytes| bytes == [0, 0, 0, 1])
    }

    fn boot_id(&self) -> String {
        fs::read_to_string(self.root.join("proc/sys/kernel/random/boot_id"))
            .map(|id| id.trim().to_owned())
            .unwrap_or_default()
    }

    fn has_small_pages(&self) -> bool {
        self.file("kernel8.img").is_ok_and(|p| p.is_file())
    }
}

/// Runs the test in a child, so that a wrong calculation cannot take the
/// daemon and with it the fan down.
#[derive(Default)]
pub struct StressProcess {
    child: Option<Child>,
    started: Option<Instant>,
    rounds: Arc<AtomicU64>,
    errors: Arc<AtomicU64>,
    ended: Option<bool>,
}

impl StressRunner for StressProcess {
    fn start(&mut self, seconds: u32, _config: &BootConfig) -> Result<()> {
        self.stop();
        self.rounds = Arc::default();
        self.errors = Arc::default();
        self.ended = None;
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--stress")
            .arg(seconds.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let (rounds, errors) = (self.rounds.clone(), self.errors.clone());
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(|l| l.ok()) {
                    let mut numbers = line.split(' ').map(str::parse::<u64>);
                    if let (Some(Ok(r)), Some(Ok(e))) = (numbers.next(), numbers.next()) {
                        rounds.store(r, Ordering::Relaxed);
                        errors.store(e, Ordering::Relaxed);
                    }
                }
            });
        }
        self.child = Some(child);
        self.started = Some(Instant::now());
        Ok(())
    }

    fn progress(&mut self) -> StressProgress {
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(None) => {}
                Ok(Some(status)) => {
                    self.ended = Some(status.success());
                    self.child = None;
                }
                Err(_) => self.ended = Some(false),
            }
        }
        StressProgress {
            elapsed: self.started.map_or(0, |s| s.elapsed().as_secs() as u32),
            rounds: self.rounds.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            ended: self.ended,
            crashed: false,
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for StressProcess {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pi(flag: u8) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let put = |file: &str, bytes: &[u8]| {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        };
        put(
            "proc/device-tree/model",
            b"Raspberry Pi 5 Model B Rev 1.0\0",
        );
        put(
            "proc/device-tree/chosen/bootloader/tryboot",
            &[0, 0, 0, flag],
        );
        put("proc/sys/kernel/random/boot_id", b"abc-def\n");
        put("boot/firmware/config.txt", b"dtparam=audio=on\n");
        dir
    }

    #[test]
    fn reads_and_replaces_the_files() {
        let dir = pi(0);
        let mut files = FirmwareFiles::find(dir.path());
        assert!(files.available() && !files.is_trial());
        assert_eq!(files.boot_id(), "abc-def");
        files.save_trial("trial\n").unwrap();
        assert_eq!(files.config().unwrap(), "dtparam=audio=on\n");
        files.save_config("one\n").unwrap();
        files.save_config("two\n").unwrap();
        files.remove_trial().unwrap();
        files.remove_trial().unwrap();
        assert_eq!(files.config().unwrap(), "two\n");

        let boot = dir.path().join("boot/firmware");
        let original = fs::read_to_string(boot.join(ORIGINAL)).unwrap();
        assert_eq!(original, "dtparam=audio=on\n", "the first version is kept");
        let mut names: Vec<_> = fs::read_dir(boot)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["config.txt", ORIGINAL], "nothing is left behind");
    }

    #[test]
    fn sees_the_flag_of_a_trial() {
        assert!(FirmwareFiles::find(pi(1).path()).is_trial());
    }

    #[test]
    fn leaves_other_boards_alone() {
        let dir = pi(0);
        fs::write(
            dir.path().join("proc/device-tree/model"),
            "Raspberry Pi 4 Model B Rev 1.4\0",
        )
        .unwrap();
        let mut files = FirmwareFiles::find(dir.path());
        assert!(!files.available());
        assert!(files.save_config("x").is_err());
    }
}
