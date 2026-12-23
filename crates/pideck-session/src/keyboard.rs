//! Finds the keyboard layout the user already has. The compositor would
//! otherwise start with an American one.

use std::path::{Path, PathBuf};

/// Variables for libxkbcommon.
pub fn settings() -> Vec<(&'static str, String)> {
    let home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")));
    let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
    let plasma = home
        .map(|dir| read(&dir.join("kxkbrc")))
        .unwrap_or_default();
    let system = read(Path::new("/etc/default/keyboard"));
    from_plasma(&plasma).unwrap_or_else(|| from_system(&system))
}

fn pick(pairs: [(&'static str, Option<&str>); 4]) -> Vec<(&'static str, String)> {
    pairs
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?.trim().to_owned())))
        .filter(|(_, value)| !value.is_empty())
        .collect()
}

/// `kxkbrc` of Plasma, if the user has chosen layouts there.
fn from_plasma(text: &str) -> Option<Vec<(&'static str, String)>> {
    let section = text
        .split("\n[")
        .find(|s| s.trim_start_matches('[').starts_with("Layout]"))?;
    let get = |key: &str| {
        section
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
    };
    if get("Use") != Some("true") || get("LayoutList").is_none_or(str::is_empty) {
        return None;
    }
    Some(pick([
        ("XKB_DEFAULT_LAYOUT", get("LayoutList")),
        ("XKB_DEFAULT_VARIANT", get("VariantList")),
        ("XKB_DEFAULT_MODEL", get("Model")),
        ("XKB_DEFAULT_OPTIONS", get("Options")),
    ]))
}

/// `/etc/default/keyboard`, a list of shell variables.
fn from_system(text: &str) -> Vec<(&'static str, String)> {
    let get = |key: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim_matches(['"', '\'']))
    };
    pick([
        ("XKB_DEFAULT_LAYOUT", get("XKBLAYOUT")),
        ("XKB_DEFAULT_VARIANT", get("XKBVARIANT")),
        ("XKB_DEFAULT_MODEL", get("XKBMODEL")),
        ("XKB_DEFAULT_OPTIONS", get("XKBOPTIONS")),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_layout_of_the_system() {
        let text = "# KEYBOARD CONFIGURATION FILE\nXKBMODEL=\"pc105\"\nXKBLAYOUT=\"de\"\nXKBVARIANT=\"\"\n";
        assert_eq!(
            from_system(text),
            [
                ("XKB_DEFAULT_LAYOUT", "de".to_owned()),
                ("XKB_DEFAULT_MODEL", "pc105".to_owned())
            ]
        );
        assert!(from_system("").is_empty());
    }

    #[test]
    fn prefers_what_was_chosen_in_plasma() {
        let text = "[$Version]\nupdate_info=x\n\n[Layout]\nLayoutList=de,us\nUse=true\nVariantList=nodeadkeys,\n";
        let found = from_plasma(text).unwrap();
        assert_eq!(found[0], ("XKB_DEFAULT_LAYOUT", "de,us".to_owned()));
        assert_eq!(found[1], ("XKB_DEFAULT_VARIANT", "nodeadkeys,".to_owned()));
        assert!(from_plasma("[Layout]\nLayoutList=de\nUse=false\n").is_none());
        assert!(from_plasma("").is_none());
    }
}
