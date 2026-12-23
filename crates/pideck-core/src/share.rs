//! Shared folders of other computers, for example of a NAS. The password is
//! never part of these types, it only lives in a file for root.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Where shared folders appear.
pub const PLACE: &str = "/media/pideck";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    /// Name of the folder it appears as.
    pub id: String,
    /// Name or address of the other computer.
    pub host: String,
    /// What the folder is called there.
    pub name: String,
    /// Empty for a folder open to everybody.
    #[serde(default)]
    pub user: String,
    /// Who the files belong to on this side.
    #[serde(default)]
    pub uid: u32,
    #[serde(default)]
    pub gid: u32,
}

/// For the journal, without the user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareState {
    pub id: String,
    pub host: String,
    pub name: String,
    pub connected: bool,
}

impl Share {
    pub fn validate(&self) -> Result<()> {
        let id = !self.id.is_empty()
            && self.id.len() <= 40
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !id {
            return Err(Error::invalid(
                "the name has small letters, digits and underscores",
            ));
        }
        let host = !self.host.is_empty()
            && self.host.len() <= 253
            && !self.host.starts_with(['-', '.'])
            && self
                .host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._".contains(c));
        if !host {
            return Err(Error::invalid("not the name or address of a computer"));
        }
        // Slashes and commas would mean something to mount.
        let name = !self.name.is_empty()
            && self.name.len() <= 80
            && !self.name.starts_with(['-', '.'])
            && !self
                .name
                .chars()
                .any(|c| c.is_control() || "/\\,\"'%$`|<>*?".contains(c) && c != '$');
        if !name {
            return Err(Error::invalid("not the name of a shared folder"));
        }
        if self.user.len() > 104 || self.user.chars().any(char::is_control) {
            return Err(Error::invalid("not a user name"));
        }
        Ok(())
    }

    /// A folder name made of what the share is called. `taken` are the others.
    pub fn id_for(name: &str, taken: &[Self]) -> String {
        let plain: String = name
            .to_lowercase()
            .replace('ä', "ae")
            .replace('ö', "oe")
            .replace('ü', "ue")
            .replace('ß', "ss")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(30)
            .collect();
        let plain = plain.trim_matches('_');
        let plain = if plain.is_empty() { "share" } else { plain };
        let mut id = plain.to_owned();
        let mut n = 2;
        while taken.iter().any(|s| s.id == id) {
            id = format!("{plain}_{n}");
            n += 1;
        }
        id
    }

    pub fn path(&self) -> String {
        format!("{PLACE}/{}", self.id)
    }

    /// The unit systemd uses for this folder. Nothing in it needs escaping.
    pub fn unit(&self, kind: &str) -> String {
        format!("media-pideck-{}.{kind}", self.id)
    }

    pub fn source(&self) -> String {
        format!("//{}/{}", self.host, self.name)
    }

    /// `soft` lets programs fail instead of hang when the Wi-Fi is gone.
    pub fn options(&self, credentials: &str) -> String {
        let login = if self.user.is_empty() {
            "guest".to_owned()
        } else {
            format!("credentials={credentials}")
        };
        format!(
            "{login},uid={},gid={},file_mode=0664,dir_mode=0775,iocharset=utf8,soft,echo_interval=10,nosuid,nodev,noexec",
            self.uid, self.gid
        )
    }

    pub fn state(&self, connected: bool) -> ShareState {
        ShareState {
            id: self.id.clone(),
            host: self.host.clone(),
            name: self.name.clone(),
            connected,
        }
    }
}

/// The file mount.cifs reads. `DOMAIN\user` is split.
pub fn credentials(user: &str, password: &str) -> Result<String> {
    if password.chars().any(char::is_control) {
        return Err(Error::invalid("a password is a single line"));
    }
    let (domain, user) = match user.split_once('\\') {
        Some((domain, user)) => (Some(domain), user),
        None => (None, user),
    };
    let domain = domain.map(|d| format!("domain={d}\n")).unwrap_or_default();
    Ok(format!("username={user}\npassword={password}\n{domain}"))
}

/// What went wrong, in one word for the interface: `password`, `missing`,
/// `unreachable` or the message itself.
pub fn explain(output: &str) -> String {
    let line = output
        .lines()
        .find(|l| l.contains("mount error"))
        .or_else(|| output.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or_default()
        .trim();
    let code = |n: u32| line.contains(&format!("mount error({n})"));
    if code(13) || code(1) || code(126) {
        "password".into()
    } else if code(2) || code(6) {
        "missing".into()
    } else if [110, 111, 112, 113, 115, 101].into_iter().any(code)
        || line.contains("could not resolve address")
    {
        "unreachable".into()
    } else {
        line.to_owned()
    }
}

/// What the kernel says about our folders: the path and its kind, where
/// `autofs` means that it is only connected when somebody looks.
pub fn mounted(mountinfo: &str, path: &str) -> Option<String> {
    mountinfo
        .lines()
        .filter_map(|line| {
            let (before, after) = line.split_once(" - ")?;
            (before.split(' ').nth(4)? == path).then(|| after.split(' ').next())?
        })
        .next_back()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share() -> Share {
        Share {
            id: "spiele".into(),
            host: "nas.example".into(),
            name: "Spiele & mehr".into(),
            user: "deck".into(),
            uid: 1000,
            gid: 1000,
        }
    }

    #[test]
    fn only_sensible_names_get_through() {
        assert!(share().validate().is_ok());
        let with = |change: fn(&mut Share)| {
            let mut s = share();
            change(&mut s);
            s.validate().is_ok()
        };
        assert!(with(|s| s.host = "192.0.2.7".into()));
        assert!(with(|s| s.name = "daten$".into()));
        assert!(!with(|s| s.host = "-oops".into()));
        assert!(!with(|s| s.host = "nas/x".into()));
        assert!(!with(|s| s.name = "a,uid=0".into()));
        assert!(!with(|s| s.name = "../etc".into()));
        assert!(!with(|s| s.name = "a/b".into()));
        assert!(!with(|s| s.id = "a-b".into()));
        assert!(!with(|s| s.user = "a\npassword=x".into()));
    }

    #[test]
    fn folder_names_are_simple_and_unique() {
        assert_eq!(Share::id_for("Bücher & mehr", &[]), "buecher___mehr");
        assert_eq!(Share::id_for("Spiele", &[share()]), "spiele_2");
        assert_eq!(Share::id_for("日本", &[]), "share");
        assert_eq!(share().unit("mount"), "media-pideck-spiele.mount");
    }

    #[test]
    fn the_password_stays_in_its_file() {
        let options = share().options("/etc/pideck/credentials/spiele");
        assert!(options.contains("credentials=/etc/pideck/credentials/spiele"));
        assert!(options.contains("soft"));
        let open = Share {
            user: String::new(),
            ..share()
        };
        assert!(open.options("/x").starts_with("guest,"));
        assert_eq!(
            credentials("WORK\\me", "a b,c").unwrap(),
            "username=me\npassword=a b,c\ndomain=WORK\n"
        );
        assert!(credentials("me", "a\ndomain=x").is_err());
    }

    #[test]
    fn explains_the_usual_troubles() {
        let text = "mount error(13): Permission denied\nRefer to the mount.cifs(8) manual page (e.g. man mount.cifs)\n";
        assert_eq!(explain(text), "password");
        assert_eq!(
            explain("mount error(2): No such file or directory\nRefer to"),
            "missing"
        );
        assert_eq!(
            explain("mount error: could not resolve address for nas: Unknown error"),
            "unreachable"
        );
        assert_eq!(explain("something else\n"), "something else");
    }

    #[test]
    fn reads_the_state_of_the_kernel() {
        let text = "36 35 0:33 / /media/pideck/spiele rw - autofs systemd-1 rw\n\
                    37 36 0:52 / /media/pideck/spiele rw,nosuid - cifs //nas/Spiele rw\n\
                    38 35 0:53 / /media/pideck/musik rw - autofs systemd-1 rw\n";
        assert_eq!(mounted(text, "/media/pideck/spiele").unwrap(), "cifs");
        assert_eq!(mounted(text, "/media/pideck/musik").unwrap(), "autofs");
        assert!(mounted(text, "/media/pideck/none").is_none());
    }
}
