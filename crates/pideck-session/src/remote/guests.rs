//! Who may come in. The first time takes the code on the screen of the deck,
//! after that the browser has a token of its own.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::broadcast;

use super::{News, tell};

/// Wrong codes until nobody may try for a while.
const TRIES: u32 = 5;
const FIRST_PAUSE: u64 = 30;
const LONGEST_PAUSE: u64 = 900;
const MOST_KNOWN: usize = 20;

/// A device that was let in for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Device {
    /// Hash of its token, the token itself is nowhere here.
    token: String,
    name: String,
    /// Seconds since 1970.
    last: u64,
}

/// What the interface hears about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Known {
    pub id: String,
    pub name: String,
    pub last: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Visitor {
    pub name: String,
    /// `screen` or `hand`.
    pub kind: &'static str,
}

struct Lobby {
    code: String,
    key: String,
    wrong: u32,
    pause: u64,
    closed_until: Option<Instant>,
    devices: Vec<Device>,
    /// Those who did not want to be remembered, until the page is switched
    /// off.
    passing: Vec<Device>,
    here: BTreeMap<u64, (String, Visitor)>,
}

pub struct Guests {
    file: PathBuf,
    lobby: Mutex<Lobby>,
    /// Hashes of tokens that are not good any more.
    gone: broadcast::Sender<String>,
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    // Only fails on kernels from before 2014.
    rustix::rand::getrandom(&mut bytes, rustix::rand::GetRandomFlags::empty())
        .expect("random numbers");
    bytes
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .map(|half| char::from(DIGITS[usize::from(half)]))
        .collect()
}

fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// Six digits, all of them equally likely.
fn new_code() -> String {
    loop {
        let number = u32::from_le_bytes(random());
        if number < u32::MAX - u32::MAX % 1_000_000 {
            return format!("{:06}", number % 1_000_000);
        }
    }
}

fn new_key() -> String {
    hex(&random::<16>())
}

/// Takes as long for a wrong one as for the right one.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What a browser calls itself, without anything that could be trouble.
fn plain_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || " .-_()".contains(*c))
        .take(40)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "Browser".into()
    } else {
        name.into()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    /// The token for the browser.
    Welcome(String),
    Wrong,
    /// Seconds until the next try.
    Closed(u64),
}

impl Guests {
    pub fn open(place: &Path) -> Self {
        let file = place.join("devices.json");
        let devices = fs::read(&file)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        Self {
            file,
            lobby: Mutex::new(Lobby {
                code: new_code(),
                key: new_key(),
                wrong: 0,
                pause: FIRST_PAUSE,
                closed_until: None,
                devices,
                passing: Vec::new(),
                here: BTreeMap::new(),
            }),
            gone: broadcast::channel(16).0,
        }
    }

    fn lobby(&self) -> MutexGuard<'_, Lobby> {
        self.lobby.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the interface everything at the beginning.
    pub fn introduce(&self) {
        let lobby = self.lobby();
        tell_code(&lobby);
        tell_known(&lobby);
        tell(&News::Visitors(Vec::new()));
    }

    /// `secret` is the code or the key.
    pub fn enter(&self, secret: &str, name: &str, stay: bool) -> Entry {
        let mut lobby = self.lobby();
        let lobby = &mut *lobby;
        let now = Instant::now();
        if let Some(until) = lobby.closed_until {
            if until > now {
                return Entry::Closed((until - now).as_secs() + 1);
            }
            lobby.closed_until = None;
        }
        let digits: String = secret.chars().filter(|c| !c.is_whitespace()).collect();
        if !same(&digits, &lobby.code) && !same(secret, &lobby.key) {
            lobby.wrong += 1;
            if lobby.wrong < TRIES {
                return Entry::Wrong;
            }
            // Guessing starts all over again each time.
            let pause = lobby.pause;
            lobby.wrong = 0;
            lobby.pause = (pause * 2).min(LONGEST_PAUSE);
            lobby.closed_until = Some(now + Duration::from_secs(pause));
            lobby.code = new_code();
            lobby.key = new_key();
            tell_code(lobby);
            tell(&News::Locked(pause));
            return Entry::Closed(pause);
        }
        let token = hex(&random::<32>());
        let device = Device {
            token: hash(&token),
            name: plain_name(name),
            last: today(),
        };
        if stay {
            lobby.devices.push(device);
            if lobby.devices.len() > MOST_KNOWN {
                // The one that has not been here for the longest time.
                let oldest = (0..lobby.devices.len()).min_by_key(|&i| lobby.devices[i].last);
                if let Some(at) = oldest {
                    let _ = self.gone.send(lobby.devices.remove(at).token);
                }
            }
            self.save(&lobby.devices);
            tell_known(lobby);
        } else {
            lobby.passing.push(device);
        }
        lobby.wrong = 0;
        lobby.pause = FIRST_PAUSE;
        lobby.code = new_code();
        lobby.key = new_key();
        tell_code(lobby);
        Entry::Welcome(token)
    }

    /// The hash of the token and the name of the device if it may come in.
    pub fn knows(&self, token: &str) -> Option<(String, String)> {
        let token = hash(token);
        let mut lobby = self.lobby();
        let lobby = &mut *lobby;
        if let Some(one) = lobby.passing.iter().find(|d| same(&d.token, &token)) {
            return Some((token, one.name.clone()));
        }
        let at = lobby.devices.iter().position(|d| same(&d.token, &token))?;
        let name = lobby.devices[at].name.clone();
        let now = today();
        // The day is enough, that saves the disk.
        if now.abs_diff(lobby.devices[at].last) > 6 * 3600 {
            lobby.devices[at].last = now;
            self.save(&lobby.devices);
            tell_known(lobby);
        }
        Some((token, name))
    }

    /// `id` is the beginning of the hash, or all of it.
    pub fn forget(&self, id: &str) {
        if id.len() < 8 {
            return;
        }
        let mut lobby = self.lobby();
        let lobby = &mut *lobby;
        for list in [&mut lobby.devices, &mut lobby.passing] {
            list.retain(|d| {
                let stays = !d.token.starts_with(id);
                if !stays {
                    let _ = self.gone.send(d.token.clone());
                }
                stays
            });
        }
        self.save(&lobby.devices);
        tell_known(lobby);
    }

    /// Says when somebody has to leave.
    pub fn farewells(&self) -> broadcast::Receiver<String> {
        self.gone.subscribe()
    }

    pub fn arrive(&self, number: u64, token: String, visitor: Visitor) {
        let mut lobby = self.lobby();
        lobby.here.insert(number, (token, visitor));
        tell_visitors(&lobby);
    }

    pub fn leave(&self, number: u64) {
        let mut lobby = self.lobby();
        if lobby.here.remove(&number).is_some() {
            tell_visitors(&lobby);
        }
    }

    fn save(&self, devices: &[Device]) {
        let write = || -> std::io::Result<()> {
            let new = self.file.with_extension("new");
            let _ = fs::remove_file(&new);
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&new)?;
            file.write_all(&serde_json::to_vec(devices)?)?;
            file.sync_all()?;
            fs::rename(&new, &self.file)
        };
        if let Err(e) = write() {
            eprintln!("nobody is remembered: {}: {e}", self.file.display());
        }
    }
}

fn tell_code(lobby: &Lobby) {
    tell(&News::Code {
        code: lobby.code.clone(),
        key: lobby.key.clone(),
    });
}

fn tell_known(lobby: &Lobby) {
    let mut known: Vec<Known> = lobby
        .devices
        .iter()
        .map(|d| Known {
            id: d.token[..16.min(d.token.len())].to_owned(),
            name: d.name.clone(),
            last: d.last,
        })
        .collect();
    known.sort_by_key(|k| std::cmp::Reverse(k.last));
    tell(&News::Known(known));
}

fn tell_visitors(lobby: &Lobby) {
    // A page with the screen and the touch pad is one device in one place.
    let mut list: Vec<Visitor> = Vec::new();
    for (_, visitor) in lobby.here.values() {
        if !list.contains(visitor) {
            list.push(visitor.clone());
        }
    }
    tell(&News::Visitors(list));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_good_for_one_device() {
        let dir = tempfile::tempdir().unwrap();
        let guests = Guests::open(dir.path());
        let code = guests.lobby().code.clone();
        let spaced = format!("{} {}", &code[..3], &code[3..]);
        let Entry::Welcome(token) = guests.enter(&spaced, "Chrome <Windows>", true) else {
            panic!("the right code");
        };
        assert_eq!(guests.knows(&token).unwrap().1, "Chrome Windows");
        assert_eq!(guests.knows("somebody else"), None);
        assert_eq!(guests.enter(&code, "again", true), Entry::Wrong);
        // Nobody can read the token out of the file.
        let text = fs::read_to_string(dir.path().join("devices.json")).unwrap();
        assert!(!text.contains(&token));

        // Still known after the next start, until it is forgotten.
        let later = Guests::open(dir.path());
        let (id, _) = later.knows(&token).unwrap();
        let mut farewells = later.farewells();
        later.forget(&id[..16]);
        assert_eq!(later.knows(&token), None);
        assert_eq!(farewells.try_recv().unwrap(), id);
        assert_eq!(Guests::open(dir.path()).knows(&token), None);
    }

    #[test]
    fn whoever_does_not_stay_is_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let guests = Guests::open(dir.path());
        let key = guests.lobby().key.clone();
        let Entry::Welcome(token) = guests.enter(&key, "", false) else {
            panic!("the right key");
        };
        assert_eq!(guests.knows(&token).unwrap().1, "Browser");
        assert_eq!(Guests::open(dir.path()).knows(&token), None);
    }

    #[test]
    fn nobody_can_guess() {
        let dir = tempfile::tempdir().unwrap();
        let guests = Guests::open(dir.path());
        let first = guests.lobby().code.clone();
        for _ in 1..TRIES {
            assert_eq!(guests.enter("nonsense", "", true), Entry::Wrong);
        }
        assert_eq!(
            guests.enter("nonsense", "", true),
            Entry::Closed(FIRST_PAUSE)
        );
        // Not even the right one helps now, and it is a new one.
        let second = guests.lobby().code.clone();
        assert_ne!(first, second);
        assert!(matches!(guests.enter(&second, "", true), Entry::Closed(_)));
        guests.lobby().closed_until = None;
        assert!(matches!(guests.enter(&second, "", true), Entry::Welcome(_)));
    }

    #[test]
    fn codes_have_six_digits() {
        for _ in 0..50 {
            let code = new_code();
            assert!(code.len() == 6 && code.chars().all(|c| c.is_ascii_digit()));
        }
        assert_eq!(new_key().len(), 32);
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("ab", "abc"));
    }
}
