//! Takes private details out of a text before an assistant sees it.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex_lite::{Captures, Regex};

const UNITS: [&str; 10] = [
    "service",
    "socket",
    "timer",
    "mount",
    "automount",
    "swap",
    "path",
    "scope",
    "slice",
    "target",
];

struct Rules {
    secret: Regex,
    login: Regex,
    token: Regex,
    mail: Regex,
    mac: Regex,
    ip4: Regex,
    ip6: Regex,
    wifi: Regex,
    home: Regex,
}

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    #[allow(clippy::expect_used)]
    RULES.get_or_init(|| {
        let rule = |text| Regex::new(text).expect("the rules are fixed and tested");
        Rules {
            secret: rule(
                r#"(?i)\b(pass(?:word|wd|phrase|code)?|psk|token|secret|api[_-]?key|authorization|bearer|credentials?)(["']?\s*[:=]\s*(?:bearer\s+|basic\s+)?)(?:"[^"]*"|'[^']*'|[^\s"',;]+)"#,
            ),
            login: rule(r"://[^/\s:@]+:[^/\s@]+@"),
            token: rule(
                r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9_-]{16,}|eyJ[A-Za-z0-9_-]{16,}[A-Za-z0-9_.-]*)",
            ),
            mail: rule(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b"),
            mac: rule(r"\b[0-9A-Fa-f]{2}(?::[0-9A-Fa-f]{2}){5}(?::[0-9A-Fa-f]{2}:[0-9A-Fa-f]{2})?\b"),
            ip4: rule(r"\b(?:\d{1,3}\.){3}\d{1,3}\b"),
            ip6: rule(
                r"(?i)\b(?:[0-9a-f]{1,4}:){7}[0-9a-f]{1,4}\b|\b[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*::(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*)?",
            ),
            wifi: rule(
                r#"(?i)\b(ssid|essid|access point|network|connection)(\s*[:=]?\s*)(?:"[^"]+"|'[^']+')"#,
            ),
            home: rule(r"/home/[^/\s:'\x22]+"),
        }
    })
}

/// Replaces private details. The same address always gets the same name, so
/// that a log still makes sense.
#[derive(Default)]
pub struct Redactor {
    /// Words only this deck knows, such as its host name.
    names: Vec<(String, &'static str)>,
    seen: HashMap<String, String>,
}

impl Redactor {
    /// Hides a word wherever it stands by itself. Very short and very common
    /// ones would only make the text unreadable.
    pub fn hide(&mut self, word: &str, name: &'static str) {
        let word = word.trim();
        if word.len() >= 3 && !["pi", "root", "localhost", "raspberrypi"].contains(&word) {
            self.names.push((word.to_owned(), name));
        }
    }

    fn numbered(&mut self, kind: &str, value: &str) -> String {
        let key = format!("{kind}{}", value.to_lowercase());
        if let Some(name) = self.seen.get(&key) {
            return name.clone();
        }
        let number = self.seen.keys().filter(|k| k.starts_with(kind)).count() + 1;
        let name = format!("<{kind}-{number}>");
        self.seen.insert(key, name.clone());
        name
    }

    pub fn clean(&mut self, text: &str) -> String {
        let r = rules();
        let text = r.login.replace_all(text, "://<login>@");
        let text = r.token.replace_all(&text, "<token>");
        let text = r.secret.replace_all(&text, "$1$2<removed>");
        let text = r.mail.replace_all(&text, |c: &Captures| {
            // Units of systemd can look the same.
            let last = c[0].rsplit('.').next().unwrap_or_default();
            if UNITS.contains(&last) {
                c[0].to_owned()
            } else {
                "<mail>".to_owned()
            }
        });
        let text = r.wifi.replace_all(&text, "$1$2<name>");
        let text = r.home.replace_all(&text, "/home/<user>");
        let text = r
            .mac
            .replace_all(&text, |c: &Captures| self.numbered("mac", &c[0]));
        let text = r.ip4.replace_all(&text, |c: &Captures| {
            let parts: Vec<u16> = c[0].split('.').filter_map(|p| p.parse().ok()).collect();
            // Says nothing about the network at home, or is no address.
            if parts[0] == 127 || parts == [0, 0, 0, 0] || parts.iter().any(|p| *p > 255) {
                c[0].to_owned()
            } else {
                self.numbered("ip", &c[0])
            }
        });
        let mut text = r
            .ip6
            .replace_all(&text, |c: &Captures| self.numbered("ip6", &c[0]))
            .into_owned();
        for (word, name) in &self.names {
            text = replace_word(&text, word, name);
        }
        text
    }
}

fn replace_word(text: &str, word: &str, name: &str) -> String {
    let inside = |c: char| c.is_alphanumeric() || c == '_';
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(word) {
        let end = at + word.len();
        let alone = !rest[..at].chars().next_back().is_some_and(inside)
            && !rest[end..].chars().next().is_some_and(inside);
        result.push_str(&rest[..at]);
        result.push_str(if alone { name } else { word });
        rest = &rest[end..];
    }
    result + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &str) -> String {
        let mut r = Redactor::default();
        r.hide("overdeck", "<host>");
        r.hide("Villa Kunterbunt", "<name>");
        r.clean(text)
    }

    #[test]
    fn removes_private_details() {
        for (before, after) in [
            ("password=hunter2 user=x", "password=<removed> user=x"),
            (r#"{"psk": "geheim 1"}"#, r#"{"psk": <removed>}"#),
            (
                "Authorization: Bearer abc.def",
                "Authorization: Bearer <removed>",
            ),
            (
                "mount //nas/x cifs://me:pw@host/x",
                "mount //nas/x cifs://<login>@host/x",
            ),
            ("using ghp_0123456789abcdefghijABCD", "using <token>"),
            ("mail to someone@example.org now", "mail to <mail> now"),
            (
                "wlan0: associated with 2c:cf:67:11:22:33",
                "wlan0: associated with <mac-1>",
            ),
            (
                "DHCP 192.168.178.20 from 192.168.178.1",
                "DHCP <ip-1> from <ip-2>",
            ),
            (
                "192.168.178.20, again 192.168.178.20",
                "<ip-1>, again <ip-1>",
            ),
            (
                "address fe80::1a2b:3c4d on wlan0",
                "address <ip6-1> on wlan0",
            ),
            (
                "(wifi) connection 'My WLAN' has",
                "(wifi) connection <name> has",
            ),
            ("ssid=\"My WLAN\"", "ssid=<name>"),
            (
                "overdeck sshd: /home/dennis/.ssh",
                "<host> sshd: /home/<user>/.ssh",
            ),
            ("joined Villa Kunterbunt", "joined <name>"),
        ] {
            assert_eq!(clean(before), after);
        }
    }

    #[test]
    fn leaves_the_rest_alone() {
        for text in [
            "nvme nvme0: I/O tag 12 QID 3 timeout, aborting",
            "listening on 127.0.0.1:631",
            "started at 12:34:56, took 3.2 s",
            "kernel 6.12.47+rpt-rpi-2712, over-voltage 0",
            "pci 0001:01:00.0: BAR 0",
            "overdecks are not hosts",
            "std::sync::Mutex poisoned",
            "app-pulseaudio@autostart.service: Failed with result 'exit-code'.",
        ] {
            assert_eq!(clean(text), text);
        }
    }
}
