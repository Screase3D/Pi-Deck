//! The computer around Pi-Deck: its name, its time, access over SSH and what
//! comes up after switching on.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Something the login screen can start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Name of the file without its ending.
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct HostState {
    pub hostname: String,
    pub timezone: String,
    /// Missing without an SSH server.
    pub ssh: Option<bool>,
    pub sessions: Vec<Session>,
    /// What starts next. Missing if the login screen is an unknown one.
    pub session: Option<String>,
    /// Nobody is asked for a password after switching on.
    pub autologin: bool,
    /// Who that is for.
    pub autologin_user: Option<String>,
    /// Such as `sddm`. Missing if there is none.
    pub login_screen: Option<String>,
}

pub trait Host: Send + Sync {
    fn state(&self) -> HostState;
    fn timezones(&self) -> Vec<String>;
    fn set_hostname(&self, name: &str) -> Result<()>;
    fn set_timezone(&self, zone: &str) -> Result<()>;
    fn set_ssh(&self, on: bool) -> Result<()>;
    fn set_session(&self, id: &str) -> Result<()>;
    /// Empty for nobody.
    fn set_autologin(&self, user: &str) -> Result<()>;
}

pub fn check_hostname(name: &str) -> Result<()> {
    let plain = (1..=63).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if plain {
        Ok(())
    } else {
        Err(Error::invalid(
            "a name has 1 to 63 small letters, digits and hyphens",
        ))
    }
}

/// Only the form. Whether the zone exists is up to the host.
pub fn check_timezone(zone: &str) -> Result<()> {
    let plain = !zone.is_empty()
        && zone.len() < 64
        && zone.split('/').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic())
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c))
        });
    if plain {
        Ok(())
    } else {
        Err(Error::invalid(format!("not a time zone: {zone}")))
    }
}

pub fn check_session(id: &str) -> Result<()> {
    let plain = !id.is_empty()
        && !id.starts_with(['.', '-'])
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if plain {
        Ok(())
    } else {
        Err(Error::invalid(format!("not a session: {id}")))
    }
}

/// Only the form. Whether there is such a user is up to the host.
pub fn check_user(name: &str) -> Result<()> {
    let plain = name.len() <= 32
        && !name.starts_with('-')
        && name.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' || c == '.'
        });
    if plain {
        Ok(())
    } else {
        Err(Error::invalid("not the name of a user"))
    }
}

// ------------------------------------------------------------ ini files

/// Values of an ini file. Later ones win, like the login screens do it.
pub(crate) type Ini = BTreeMap<(String, String), String>;

pub(crate) fn read_ini(text: &str, into: &mut Ini) {
    let mut section = String::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            name.clone_into(&mut section);
        } else if line.starts_with(['#', ';']) {
        } else if let Some((key, value)) = line.split_once('=') {
            into.insert(
                (section.clone(), key.trim().to_owned()),
                value.trim().to_owned(),
            );
        }
    }
}

/// Changes one value and leaves everything else as it is.
fn write_ini(text: &str, section: &str, key: &str, value: &str) -> String {
    let header = format!("[{section}]");
    let entry = format!("{key}={value}");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let Some(start) = lines.iter().position(|l| l.trim() == header) else {
        if lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push(header);
        lines.push(entry);
        return lines.join("\n") + "\n";
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |n| start + 1 + n);
    let known = lines[start + 1..end]
        .iter()
        .position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key));
    match known {
        Some(at) => lines[start + 1 + at] = entry,
        None => lines.insert(start + 1, entry),
    }
    lines.join("\n") + "\n"
}

/// Turns a value into a comment.
fn mute_ini(text: &str, section: &str, key: &str) -> String {
    let mut inside = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim_start().starts_with('[') {
                inside = line.trim() == format!("[{section}]");
            }
            let ours = inside && line.split_once('=').is_some_and(|(k, _)| k.trim() == key);
            if ours {
                format!("#{line}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    lines.join("\n") + "\n"
}

// -------------------------------------------------------------- the real one

pub struct Linux {
    root: PathBuf,
}

enum LoginScreen {
    Sddm,
    Lightdm,
}

const SDDM_STATE: &str = "var/lib/sddm/state.conf";
/// Read after all others in this directory.
const SDDM_OWN: &str = "etc/sddm.conf.d/zz-pideck.conf";
const LIGHTDM: &str = "etc/lightdm/lightdm.conf";

fn order(program: &str, args: &[&str]) -> Result<()> {
    let output = Command::new(program)
        .env("LC_ALL", "C")
        .env_remove("NOTIFY_SOCKET")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::Failed(format!("{program}: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    let reason = text.lines().next().unwrap_or("no reason given");
    Err(Error::Failed(format!("{program}: {reason}")))
}

impl Default for Linux {
    fn default() -> Self {
        Self::at("/")
    }
}

impl Linux {
    fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap_or_default()
    }

    /// Writes in place, so that the file keeps its owner.
    fn write(&self, path: &str, text: &str) -> Result<()> {
        let path = self.root.join(path);
        let fresh = !path.exists();
        std::fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
        if fresh {
            // The service writes for itself only, but the login screen and
            // everybody else has to read these.
            let readable = std::fs::Permissions::from_mode(0o644);
            std::fs::set_permissions(&path, readable).map_err(|e| Error::io(&path, e))?;
        }
        Ok(())
    }

    fn login_screen(&self) -> Option<LoginScreen> {
        let link = std::fs::read_link(self.root.join("etc/systemd/system/display-manager.service"))
            .ok()?;
        match link.file_name()?.to_str()? {
            "sddm.service" => Some(LoginScreen::Sddm),
            "lightdm.service" => Some(LoginScreen::Lightdm),
            _ => None,
        }
    }

    /// Everything SDDM reads, in its order.
    fn sddm(&self) -> Ini {
        let mut ini = Ini::new();
        for dir in ["usr/lib/sddm/sddm.conf.d", "etc/sddm.conf.d"] {
            let mut files: Vec<_> = std::fs::read_dir(self.root.join(dir))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "conf"))
                .collect();
            files.sort();
            for file in files {
                read_ini(&std::fs::read_to_string(file).unwrap_or_default(), &mut ini);
            }
        }
        read_ini(&self.read("etc/sddm.conf"), &mut ini);
        ini
    }

    /// Path of the file behind a session.
    fn session_file(&self, id: &str) -> Option<String> {
        ["usr/share/wayland-sessions", "usr/share/xsessions"]
            .iter()
            .map(|dir| format!("{dir}/{id}.desktop"))
            .find(|path| self.root.join(path).exists())
    }

    fn sessions(&self) -> Vec<Session> {
        let mut found: Vec<Session> = Vec::new();
        for dir in ["usr/share/wayland-sessions", "usr/share/xsessions"] {
            for entry in std::fs::read_dir(self.root.join(dir))
                .into_iter()
                .flatten()
                .flatten()
            {
                let path = entry.path();
                let Some(id) = path
                    .file_name()
                    .and_then(|n| n.to_str()?.strip_suffix(".desktop"))
                else {
                    continue;
                };
                let mut ini = Ini::new();
                read_ini(
                    &std::fs::read_to_string(&path).unwrap_or_default(),
                    &mut ini,
                );
                let get = |key: &str| ini.get(&("Desktop Entry".into(), key.into()));
                let hidden = ["Hidden", "NoDisplay"]
                    .iter()
                    .any(|key| get(key).is_some_and(|v| v == "true"));
                if hidden || check_session(id).is_err() || found.iter().any(|s| s.id == id) {
                    continue;
                }
                found.push(Session {
                    id: id.to_owned(),
                    name: get("Name").map_or(id, String::as_str).to_owned(),
                });
            }
        }
        found.sort_by(|a, b| (a.id != "pideck", &a.name).cmp(&(b.id != "pideck", &b.name)));
        found
    }

    /// The one that starts with the system, whether it is known or not.
    fn login_name(&self) -> Option<String> {
        let link = self.root.join("etc/systemd/system/display-manager.service");
        let unit = std::fs::read_link(link).ok()?;
        Some(unit.file_stem()?.to_str()?.to_owned())
    }

    /// Somebody who logs in, not a user of a service.
    fn is_person(&self, name: &str) -> bool {
        self.read("etc/passwd").lines().any(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            fields.first() == Some(&name)
                && fields
                    .get(2)
                    .and_then(|id| id.parse::<u32>().ok())
                    .is_some_and(|id| (1000..60000).contains(&id))
        })
    }

    /// Who comes in without a password.
    fn autologin_user(&self) -> Option<String> {
        let user = match self.login_screen()? {
            LoginScreen::Sddm => self.sddm().remove(&("Autologin".into(), "User".into())),
            LoginScreen::Lightdm => {
                let mut ini = Ini::new();
                read_ini(&self.read(LIGHTDM), &mut ini);
                ini.remove(&("Seat:*".into(), "autologin-user".into()))
            }
        };
        user.filter(|name| !name.is_empty())
    }

    /// The chosen session and whether it starts without a password.
    fn login(&self) -> (Option<String>, bool) {
        let plain = |text: &String| {
            let name = Path::new(text).file_name()?.to_str()?;
            let id = name.strip_suffix(".desktop").unwrap_or(name);
            (!id.is_empty()).then(|| id.to_owned())
        };
        match self.login_screen() {
            Some(LoginScreen::Sddm) => {
                let ini = self.sddm();
                let get = |key: &str| {
                    ini.get(&("Autologin".into(), key.into()))
                        .filter(|v| !v.is_empty())
                };
                if get("User").is_some() {
                    return (get("Session").and_then(plain), true);
                }
                let mut state = Ini::new();
                read_ini(&self.read(SDDM_STATE), &mut state);
                let last = state.get(&("Last".into(), "Session".into()));
                (last.and_then(plain), false)
            }
            Some(LoginScreen::Lightdm) => {
                let mut ini = Ini::new();
                read_ini(&self.read(LIGHTDM), &mut ini);
                let get = |key: &str| {
                    ini.get(&("Seat:*".into(), key.into()))
                        .filter(|v| !v.is_empty())
                };
                let auto = get("autologin-user").is_some();
                let chosen = get("autologin-session")
                    .filter(|_| auto)
                    .or_else(|| get("user-session"));
                (chosen.and_then(plain), auto)
            }
            None => (None, false),
        }
    }
}

impl Host for Linux {
    fn state(&self) -> HostState {
        let (session, autologin) = self.login();
        let zone = std::fs::read_link(self.root.join("etc/localtime"))
            .ok()
            .and_then(|p| Some(p.to_str()?.split_once("zoneinfo/")?.1.to_owned()));
        let ssh = Command::new("systemctl")
            .env_remove("NOTIFY_SOCKET")
            .args(["show", "--property=UnitFileState", "--value", "ssh.service"])
            .stdin(Stdio::null())
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|state| !state.is_empty())
            .map(|state| state == "enabled");
        HostState {
            hostname: self.read("etc/hostname").trim().to_owned(),
            timezone: zone.unwrap_or_else(|| "Etc/UTC".into()),
            ssh,
            sessions: self.sessions(),
            session,
            autologin,
            autologin_user: self.autologin_user(),
            login_screen: self.login_name(),
        }
    }

    fn timezones(&self) -> Vec<String> {
        let mut zones: Vec<String> = self
            .read("usr/share/zoneinfo/zone1970.tab")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| Some(l.split('\t').nth(2)?.to_owned()))
            .collect();
        // Countries that share the clock of a neighbour have an entry here.
        zones.extend(
            self.read("usr/share/zoneinfo/zone.tab")
                .lines()
                .filter(|l| !l.starts_with('#'))
                .filter_map(|l| Some(l.split('\t').nth(2)?.to_owned())),
        );
        zones.push("Etc/UTC".into());
        zones.sort();
        zones.dedup();
        zones
    }

    fn set_hostname(&self, name: &str) -> Result<()> {
        check_hostname(name)?;
        let old = self.read("etc/hostname").trim().to_owned();
        order("hostnamectl", &["set-hostname", "--", name])?;
        // Otherwise sudo waits for a name that nobody knows.
        let hosts = self.read("etc/hosts");
        self.write("etc/hosts", &rename_host(&hosts, &old, name))
    }

    fn set_timezone(&self, zone: &str) -> Result<()> {
        check_timezone(zone)?;
        order("timedatectl", &["set-timezone", "--", zone])
    }

    fn set_ssh(&self, on: bool) -> Result<()> {
        let verb = if on { "enable" } else { "disable" };
        order("systemctl", &["--quiet", "--now", verb, "ssh.service"])
    }

    fn set_session(&self, id: &str) -> Result<()> {
        check_session(id)?;
        let file = self
            .session_file(id)
            .ok_or_else(|| Error::NotFound(format!("there is no session {id}")))?;
        let (_, auto) = self.login();
        match self.login_screen() {
            Some(LoginScreen::Sddm) => {
                let state = self.read(SDDM_STATE);
                self.write(
                    SDDM_STATE,
                    &write_ini(&state, "Last", "Session", &format!("/{file}")),
                )?;
                if auto {
                    // Logs in again after a change of the session, as it does
                    // after switching on.
                    let mut text = self.read(SDDM_OWN);
                    text = write_ini(&text, "Autologin", "Session", id);
                    text = write_ini(&text, "Autologin", "Relogin", "true");
                    self.write(SDDM_OWN, &text)?;
                    let now = self.sddm().remove(&("Autologin".into(), "Session".into()));
                    if now.as_deref() != Some(id) {
                        return Err(Error::Failed(
                            "/etc/sddm.conf has a session of its own, remove it there".into(),
                        ));
                    }
                }
                Ok(())
            }
            Some(LoginScreen::Lightdm) => {
                let mut text = write_ini(&self.read(LIGHTDM), "Seat:*", "user-session", id);
                if auto {
                    text = write_ini(&text, "Seat:*", "autologin-session", id);
                }
                self.write(LIGHTDM, &text)
            }
            None => Err(Error::Unsupported("this login screen is not known".into())),
        }
    }

    fn set_autologin(&self, user: &str) -> Result<()> {
        check_user(user)?;
        if !user.is_empty() && !self.is_person(user) {
            return Err(Error::NotFound(format!("there is no user {user}")));
        }
        let (session, _) = self.login();
        let session = session.filter(|id| self.session_file(id).is_some());
        match self.login_screen() {
            Some(LoginScreen::Sddm) => {
                let mut text = self.read(SDDM_OWN);
                // Empty also covers a name in a file that is read earlier.
                text = write_ini(&text, "Autologin", "User", user);
                if !user.is_empty() {
                    let session = session.ok_or_else(|| {
                        Error::invalid("choose first what starts after switching on")
                    })?;
                    text = write_ini(&text, "Autologin", "Session", &session);
                    text = write_ini(&text, "Autologin", "Relogin", "true");
                }
                self.write(SDDM_OWN, &text)?;
            }
            Some(LoginScreen::Lightdm) => {
                let mut text = self.read(LIGHTDM);
                if user.is_empty() {
                    text = mute_ini(&text, "Seat:*", "autologin-user");
                } else {
                    text = write_ini(&text, "Seat:*", "autologin-user", user);
                    if let Some(session) = session {
                        text = write_ini(&text, "Seat:*", "autologin-session", &session);
                    }
                }
                self.write(LIGHTDM, &text)?;
            }
            None => return Err(Error::Unsupported("this login screen is not known".into())),
        }
        if self.autologin_user().as_deref() == Some(user).filter(|u| !u.is_empty()) {
            Ok(())
        } else {
            Err(Error::Failed(
                "/etc/sddm.conf has a user of its own, remove it there".into(),
            ))
        }
    }
}

/// Replaces the name of the machine in `/etc/hosts`.
fn rename_host(hosts: &str, old: &str, new: &str) -> String {
    let mut found = false;
    let mut lines: Vec<String> = hosts
        .lines()
        .map(|line| {
            let mut words = line.split_whitespace();
            if words.next() == Some("127.0.1.1") && (words.any(|w| w == old) || !found) {
                found = true;
                format!("127.0.1.1\t{new}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    if !found {
        lines.push(format!("127.0.1.1\t{new}"));
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(files: &[(&str, &str)], login: &str) -> (tempfile::TempDir, Linux) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        for d in ["etc/systemd/system", "etc/sddm.conf.d", "var/lib/sddm"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        std::os::unix::fs::symlink(
            format!("/usr/lib/systemd/system/{login}.service"),
            dir.path()
                .join("etc/systemd/system/display-manager.service"),
        )
        .unwrap();
        let host = Linux::at(dir.path());
        (dir, host)
    }

    const PLASMA: (&str, &str) = (
        "usr/share/wayland-sessions/plasma.desktop",
        "[Desktop Entry]\nName=Plasma (Wayland)\nExec=x\n",
    );
    const OWN: (&str, &str) = (
        "usr/share/wayland-sessions/pideck.desktop",
        "[Desktop Entry]\nName=Pi-Deck\nExec=pideck-session\n",
    );

    #[test]
    fn chooses_the_session_of_sddm() {
        let state = "[Last]\nSession=/usr/share/wayland-sessions/plasma.desktop\nUser=me\n";
        let (dir, host) = deck(&[PLASMA, OWN, (SDDM_STATE, state)], "sddm");
        assert_eq!(host.login(), (Some("plasma".into()), false));
        assert_eq!(host.sessions()[0].id, "pideck");
        assert_eq!(host.sessions()[1].name, "Plasma (Wayland)");
        host.set_session("pideck").unwrap();
        assert_eq!(host.login(), (Some("pideck".into()), false));
        let text = std::fs::read_to_string(dir.path().join(SDDM_STATE)).unwrap();
        assert!(text.contains("User=me") && !text.contains("plasma"));
        assert!(
            !dir.path().join(SDDM_OWN).exists(),
            "no login without a password"
        );
        assert!(host.set_session("nothing").is_err());
        assert!(host.set_session("../x").is_err());
    }

    #[test]
    fn keeps_an_automatic_login_of_sddm() {
        let kde = "[Autologin]\nRelogin=false\nSession=plasma\nUser=me\n";
        let (_dir, host) = deck(
            &[PLASMA, OWN, ("etc/sddm.conf.d/kde_settings.conf", kde)],
            "sddm",
        );
        assert_eq!(host.login(), (Some("plasma".into()), true));
        host.set_session("pideck").unwrap();
        assert_eq!(host.login(), (Some("pideck".into()), true));

        let (_dir, host) = deck(&[PLASMA, OWN, ("etc/sddm.conf", kde)], "sddm");
        assert!(
            host.set_session("pideck").is_err(),
            "this file has the last word"
        );
    }

    const PEOPLE: (&str, &str) = (
        "etc/passwd",
        "root:x:0:0::/root:/bin/sh\nsddm:x:105:1::/:/bin/false\nme:x:1000:1000::/home/me:/bin/bash\n",
    );

    #[test]
    fn lets_somebody_in_without_a_password() {
        let state = "[Last]\nSession=/usr/share/wayland-sessions/pideck.desktop\n";
        let (dir, host) = deck(&[PLASMA, OWN, PEOPLE, (SDDM_STATE, state)], "sddm");
        for wrong in ["root", "sddm", "nobody", "me\nx", "../me"] {
            assert!(host.set_autologin(wrong).is_err(), "{wrong}");
        }
        host.set_autologin("me").unwrap();
        assert_eq!(host.login(), (Some("pideck".into()), true));
        assert_eq!(host.autologin_user().as_deref(), Some("me"));
        host.set_session("plasma").unwrap();
        assert_eq!(host.login(), (Some("plasma".into()), true));
        assert_eq!(host.autologin_user().as_deref(), Some("me"));
        host.set_autologin("").unwrap();
        assert_eq!(host.login(), (Some("plasma".into()), false));
        // Also if another file has the name.
        let kde = "[Autologin]\nSession=plasma\nUser=me\n";
        let file = dir.path().join("etc/sddm.conf.d/kde_settings.conf");
        std::fs::write(file, kde).unwrap();
        assert_eq!(host.autologin_user(), None);
        std::fs::write(dir.path().join("etc/sddm.conf"), kde).unwrap();
        assert!(
            host.set_autologin("").is_err(),
            "this file has the last word"
        );
    }

    #[test]
    fn lets_somebody_in_with_lightdm() {
        let conf = "[LightDM]\n[Seat:*]\nuser-session=pideck\n[XDMCPServer]\nautologin-user=x\n";
        let (dir, host) = deck(&[PLASMA, OWN, PEOPLE, (LIGHTDM, conf)], "lightdm");
        host.set_autologin("me").unwrap();
        assert_eq!(host.login(), (Some("pideck".into()), true));
        host.set_autologin("").unwrap();
        assert_eq!(host.login(), (Some("pideck".into()), false));
        let text = std::fs::read_to_string(dir.path().join(LIGHTDM)).unwrap();
        assert!(text.contains("#autologin-user=me") && text.contains("\nautologin-user=x"));
    }

    #[test]
    fn chooses_the_session_of_lightdm() {
        let conf = "[LightDM]\n\n[Seat:*]\n#user-session=default\ngreeter-session=pi-greeter\nautologin-user=me\nautologin-session=plasma\nuser-session=plasma\n\n[XDMCPServer]\n";
        let (dir, host) = deck(&[PLASMA, OWN, (LIGHTDM, conf)], "lightdm");
        assert_eq!(host.login(), (Some("plasma".into()), true));
        host.set_session("pideck").unwrap();
        assert_eq!(host.login(), (Some("pideck".into()), true));
        let text = std::fs::read_to_string(dir.path().join(LIGHTDM)).unwrap();
        assert!(text.contains("greeter-session=pi-greeter") && text.contains("[XDMCPServer]"));
        assert_eq!(text.lines().count(), conf.lines().count());
    }

    #[test]
    fn does_not_touch_an_unknown_login_screen() {
        let (_dir, host) = deck(&[PLASMA, OWN], "greetd");
        assert_eq!(host.login(), (None, false));
        assert!(host.set_session("pideck").is_err());
    }

    #[test]
    fn renames_the_host_in_hosts() {
        let hosts = "127.0.0.1\tlocalhost\n::1\tlocalhost\n127.0.1.1\told\n";
        assert_eq!(
            rename_host(hosts, "old", "deck"),
            "127.0.0.1\tlocalhost\n::1\tlocalhost\n127.0.1.1\tdeck\n"
        );
        assert!(rename_host("127.0.0.1 localhost\n", "old", "deck").ends_with("127.0.1.1\tdeck\n"));
    }

    #[test]
    fn checks_names() {
        for good in ["deck", "pi-deck-5"] {
            assert!(check_hostname(good).is_ok());
        }
        for bad in ["", "-x", "x-", "Deck", "a b", "a.b", "ä"] {
            assert!(check_hostname(bad).is_err(), "{bad}");
        }
        for good in ["Europe/Berlin", "Etc/GMT+3", "America/Argentina/Ushuaia"] {
            assert!(check_timezone(good).is_ok());
        }
        for bad in ["", "../etc", "/etc", "a//b", "-x"] {
            assert!(check_timezone(bad).is_err(), "{bad}");
        }
    }
}
