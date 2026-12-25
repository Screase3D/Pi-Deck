//! Other programs in the look of Pi-Deck: dark or bright, its accent and
//! letters that can be read on a small screen.
//!
//! Files of the user are left alone. What is written here lies in a directory
//! of the session that programs ask after those of the user.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use crate::paint::Tone;

/// Part of `XDG_CONFIG_DIRS` in the session.
pub fn directory() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(runtime).join("pideck").join("xdg"))
}

struct Palette {
    ground: &'static str,
    text: &'static str,
    /// Black, red, green, yellow, blue, magenta, cyan and white.
    regular: [&'static str; 8],
    bright: [&'static str; 8],
}

const NIGHT: Palette = Palette {
    ground: "141413",
    text: "f5f4ef",
    regular: [
        "2b2a27", "e5605e", "8fb573", "dba94c", "6f9bd1", "b48ec7", "6fb5b0", "d6d2c8",
    ],
    bright: [
        "6e6a62", "f28482", "a9cf8c", "efc66b", "8fb8ea", "cfa8e2", "8dd3cd", "faf8f2",
    ],
};

const DAY: Palette = Palette {
    ground: "faf7f0",
    text: "262420",
    regular: [
        "262420", "b3372f", "4c7a34", "93690f", "2f64a3", "7d4a96", "1f7a74", "8b867b",
    ],
    bright: [
        "5f5b53", "cf4b42", "5e9142", "ab7c17", "3f79be", "965db1", "2b918a", "b5b0a4",
    ],
};

fn hex(tone: Tone) -> String {
    format!("{:02x}{:02x}{:02x}", tone.0, tone.1, tone.2)
}

fn terminal(bright: bool, accent: Tone) -> String {
    let p = if bright { DAY } else { NIGHT };
    let mut text = format!(
        "font=JetBrains Mono:size=11, monospace:size=11\npad=10x8\n\n[scrollback]\nlines=5000\n\n\
         [cursor]\nstyle=beam\ncolor={} {}\n\n\
         [colors]\nbackground={}\nforeground={}\n",
        p.ground,
        hex(accent),
        p.ground,
        p.text,
    );
    for (name, tones) in [("regular", p.regular), ("bright", p.bright)] {
        for (i, tone) in tones.iter().enumerate() {
            let _ = writeln!(text, "{name}{i}={tone}");
        }
    }
    text
}

fn gtk(bright: bool) -> String {
    format!(
        "[Settings]\ngtk-font-name=Inter 11\ngtk-application-prefer-dark-theme={}\n",
        u8::from(!bright)
    )
}

/// The name GNOME has for the colour that comes closest.
fn accent_name(tone: Tone) -> &'static str {
    let [r, g, b] = [tone.0, tone.1, tone.2].map(f32::from);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let span = high - low;
    if span < 30.0 {
        return "slate";
    }
    let sector = if high == r {
        ((g - b) / span).rem_euclid(6.0)
    } else if high == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    match sector * 60.0 {
        h if h < 12.0 => "red",
        h if h < 36.0 => "orange",
        h if h < 60.0 => "yellow",
        h if h < 150.0 => "green",
        h if h < 195.0 => "teal",
        h if h < 245.0 => "blue",
        h if h < 300.0 => "purple",
        h if h < 345.0 => "pink",
        _ => "red",
    }
}

/// The menu of Plasma. KDE keeps one list for all sessions of a user, so with
/// Plasma around ours has to use the same menu.
const PLASMA_MENU: &str = "/etc/xdg/menus/plasma-applications.menu";

/// Programs of KDE find all others through a menu. Without it, Dolphin would
/// not know a single program for a file.
const MENU: &str = r#"<!DOCTYPE Menu PUBLIC "-//freedesktop//DTD Menu 1.0//EN"
  "http://www.freedesktop.org/standards/menu-spec/1.0/menu.dtd">
<Menu>
  <Name>Applications</Name>
  <DefaultAppDirs/>
  <DefaultDirectoryDirs/>
  <Include><All/></Include>
</Menu>
"#;

fn write_menu(dir: &Path) -> Result<()> {
    let menus = dir.join("menus");
    std::fs::create_dir_all(&menus)?;
    std::fs::write(menus.join("applications.menu"), MENU)?;
    Ok(())
}

/// What the name of the menu starts with.
pub fn menu_prefix() -> Option<&'static str> {
    Path::new(PLASMA_MENU).exists().then_some("plasma-")
}

/// Has to be done before the first program starts. The list of KDE may come
/// from a time without a menu.
pub fn list_programs() {
    let own = menu_prefix().is_none().then(directory).flatten();
    if let Some(Err(e)) = own.map(|dir| write_menu(&dir)) {
        eprintln!("programs of KDE do not know the others: {e:#}");
        return;
    }
    std::thread::spawn(|| {
        let _ = Command::new("nice")
            .args(["-n", "10", "kbuildsycoca6"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}

fn write(dir: &Path, bright: bool, accent: Tone) -> Result<()> {
    for (name, text) in [
        ("foot/foot.ini", terminal(bright, accent)),
        ("gtk-3.0/settings.ini", gtk(bright)),
        ("gtk-4.0/settings.ini", gtk(bright)),
    ] {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().context("no directory")?)?;
        std::fs::write(path, text)?;
    }
    Ok(())
}

/// Programs that are open already mostly notice the second part only.
pub fn change(bright: bool, accent: Tone) {
    if let Some(Err(e)) = directory().map(|dir| write(&dir, bright, accent)) {
        eprintln!("other programs keep their look: {e:#}");
    }
    let scheme = if bright {
        "prefer-light"
    } else {
        "prefer-dark"
    };
    let pairs = [
        ("color-scheme", scheme),
        // Only newer ones know it.
        ("accent-color", accent_name(accent)),
    ];
    std::thread::spawn(move || {
        for (key, value) in pairs {
            // The browser and programs of GNOME read these.
            let _ = Command::new("gsettings")
                .args(["set", "org.gnome.desktop.interface", key, value])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::parse_tone;

    #[test]
    fn finds_the_closest_accent() {
        for (tone, name) in [
            ("#E8703A", "orange"),
            ("#4C8BD9", "blue"),
            ("#3FA39B", "teal"),
            ("#7FA650", "green"),
            ("#A07BD0", "purple"),
            ("#888888", "slate"),
        ] {
            assert_eq!(accent_name(parse_tone(tone).unwrap()), name, "{tone}");
        }
    }

    #[test]
    fn knows_all_programs() {
        let dir = tempfile::tempdir().unwrap();
        write_menu(dir.path()).unwrap();
        let text = std::fs::read_to_string(dir.path().join("menus/applications.menu")).unwrap();
        assert!(text.starts_with("<!DOCTYPE Menu") && text.contains("<Include><All/></Include>"));
    }

    #[test]
    fn writes_settings_for_other_programs() {
        let dir = tempfile::tempdir().unwrap();
        let accent = parse_tone("#E8703A").unwrap();
        write(dir.path(), false, accent).unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert!(read("foot/foot.ini").contains("background=141413"));
        assert!(read("foot/foot.ini").contains("color=141413 e8703a"));
        assert!(read("foot/foot.ini").contains("bright7=faf8f2"));
        assert!(read("gtk-3.0/settings.ini").contains("prefer-dark-theme=1"));
        write(dir.path(), true, accent).unwrap();
        assert!(read("foot/foot.ini").contains("background=faf7f0"));
        assert!(read("gtk-4.0/settings.ini").contains("prefer-dark-theme=0"));
    }
}
