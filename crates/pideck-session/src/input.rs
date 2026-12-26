//! Keyboard and pointer. The compositor reads its configuration from files,
//! so what the user chooses is merged into a copy of ours.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::keyboard;

/// What the user can choose about keyboard and pointer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Input {
    /// Such as `de`. Empty for the one the system has.
    pub layout: String,
    pub variant: String,
    /// Characters per second while a key is held.
    pub repeat_rate: u32,
    /// Milliseconds before that begins.
    pub repeat_delay: u32,
    /// -1 to 1.
    pub speed: f32,
    /// The pointer is not faster when the hand is.
    pub steady: bool,
    /// The page follows the fingers.
    pub natural: bool,
    pub scroll: f32,
    pub left_handed: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            layout: String::new(),
            variant: String::new(),
            repeat_rate: 25,
            repeat_delay: 450,
            speed: 0.0,
            steady: false,
            natural: false,
            scroll: 1.0,
            left_handed: false,
        }
    }
}

impl Input {
    /// Names go into a file of the compositor, numbers have to make sense.
    fn sane(&self) -> Self {
        let name = |text: &str| {
            let fine = text.len() <= 40
                && text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-,".contains(c));
            if fine { text.to_owned() } else { String::new() }
        };
        let number = |n: f32, least: f32, most: f32, usual: f32| {
            if n.is_finite() {
                n.clamp(least, most)
            } else {
                usual
            }
        };
        Self {
            layout: name(&self.layout),
            variant: name(&self.variant),
            repeat_rate: self.repeat_rate.clamp(5, 80),
            repeat_delay: self.repeat_delay.clamp(150, 1500),
            speed: number(self.speed, -1.0, 1.0, 0.0),
            scroll: number(self.scroll, 0.2, 5.0, 1.0),
            ..*self
        }
    }

    /// The chosen layout or the one the system has.
    pub fn keyboard(&self) -> Vec<(&'static str, String)> {
        if self.layout.is_empty() {
            return keyboard::settings();
        }
        let mut chosen = vec![("XKB_DEFAULT_LAYOUT", self.layout.clone())];
        // Set even if it is empty, the system may have one for its own layout.
        chosen.push(("XKB_DEFAULT_VARIANT", self.variant.clone()));
        chosen
    }

    fn merged(&self, ours: &str) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        let profile = if self.steady { "flat" } else { "adaptive" };
        let own = format!(
            "  <keyboard>
    <repeatRate>{}</repeatRate>
    <repeatDelay>{}</repeatDelay>
  </keyboard>
  <libinput>
    <device category=\"default\">
      <pointerSpeed>{:.2}</pointerSpeed>
      <accelProfile>{profile}</accelProfile>
      <naturalScroll>{}</naturalScroll>
      <leftHanded>{}</leftHanded>
      <scrollFactor>{:.2}</scrollFactor>
      <tap>yes</tap>
    </device>
  </libinput>
",
            self.repeat_rate,
            self.repeat_delay,
            self.speed,
            yes(self.natural),
            yes(self.left_handed),
            self.scroll,
        );
        ours.replace("</labwc_config>", &format!("{own}</labwc_config>"))
    }
}

fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
}

/// Files of this user that belong to the session.
pub fn own_file(name: &str) -> Option<PathBuf> {
    Some(config_home()?.join("pideck").join(name))
}

pub fn stored() -> Input {
    own_file("input.json")
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str::<Input>(&text).ok())
        .unwrap_or_default()
        .sane()
}

/// A copy of our configuration with the choices of the user in it.
pub fn prepare(ours: &Path, input: &Input) -> Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("no runtime directory")?;
    let dir = PathBuf::from(runtime).join("pideck").join("labwc");
    std::fs::create_dir_all(&dir)?;
    for entry in std::fs::read_dir(ours)?.flatten() {
        if entry.file_name() != "rc.xml" && entry.path().is_file() {
            std::fs::copy(entry.path(), dir.join(entry.file_name()))?;
        }
    }
    let rules = std::fs::read_to_string(ours.join("rc.xml")).context("rc.xml")?;
    std::fs::write(dir.join("rc.xml"), input.merged(&rules))?;
    let variables: Vec<String> = input
        .keyboard()
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    std::fs::write(dir.join("environment"), variables.join("\n") + "\n")?;
    Ok(dir)
}

/// Keeps the choice and tells the compositor. `false` if nothing changed.
pub fn change(input: &Input) -> Result<bool> {
    let input = input.sane();
    if input == stored() {
        return Ok(false);
    }
    let file = own_file("input.json").context("no home directory")?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&file, serde_json::to_string_pretty(&input)?)?;
    prepare(&crate::config_dir(), &input)?;
    read_again()?;
    Ok(true)
}

/// An update may have brought other rules, such as new keys. The compositor is
/// still the one from before it.
pub fn renew() -> Result<()> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("no runtime directory")?;
    let used = PathBuf::from(runtime).join("pideck/labwc/rc.xml");
    // Without a copy it reads ours directly, or it is not our compositor.
    let Ok(used) = std::fs::read_to_string(used) else {
        return Ok(());
    };
    let input = stored();
    let ours = crate::config_dir();
    let rules = std::fs::read_to_string(ours.join("rc.xml")).context("rc.xml")?;
    if input.merged(&rules) == used {
        return Ok(());
    }
    prepare(&ours, &input)?;
    read_again()
}

fn read_again() -> Result<()> {
    let compositor: i32 = std::env::var("LABWC_PID")
        .context("the compositor has not said who it is")?
        .parse()?;
    let compositor = rustix::process::Pid::from_raw(compositor).context("LABWC_PID")?;
    rustix::process::kill_process(compositor, rustix::process::Signal::HUP)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_choices_to_our_rules() {
        let ours = include_str!("../../../packaging/session/rc.xml");
        let input = Input {
            repeat_rate: 40,
            natural: true,
            speed: 0.5,
            ..Input::default()
        };
        let text = input.merged(ours);
        for part in [
            "pideck-session home",
            "<repeatRate>40</repeatRate>",
            "<naturalScroll>yes</naturalScroll>",
            "<pointerSpeed>0.50</pointerSpeed>",
        ] {
            assert!(text.contains(part), "{part}");
        }
        assert_eq!(text.matches("</labwc_config>").count(), 1);
    }

    #[test]
    fn does_not_let_anything_else_into_the_files() {
        let input = Input {
            layout: "de\nPATH=/tmp".into(),
            variant: "nodeadkeys".into(),
            repeat_rate: 9000,
            speed: f32::NAN,
            ..Input::default()
        }
        .sane();
        assert_eq!(input.layout, "");
        assert_eq!(input.variant, "nodeadkeys");
        assert_eq!(input.repeat_rate, 80);
        assert!(input.speed.abs() < f32::EPSILON);
        let chosen = Input {
            layout: "us".into(),
            ..Input::default()
        };
        assert_eq!(chosen.keyboard()[0], ("XKB_DEFAULT_LAYOUT", "us".into()));
        assert_eq!(chosen.keyboard()[1], ("XKB_DEFAULT_VARIANT", String::new()));
    }

    #[test]
    fn understands_what_the_interface_sends() {
        let input: Input = serde_json::from_str(
            r#"{"layout":"de","repeatRate":30,"natural":true,"leftHanded":true}"#,
        )
        .unwrap();
        assert_eq!(
            (input.repeat_rate, input.natural, input.left_handed),
            (30, true, true)
        );
        assert_eq!(input.repeat_delay, 450);
    }
}
