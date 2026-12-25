//! The deck in a browser: its screen for a computer, and a touch pad, a
//! keyboard and a controller for a phone.
//!
//! Runs next to the interface as the same user, only while that is wanted.
//! Everything goes over TLS with a certificate of the deck's own. Whoever
//! comes for the first time needs the code on the screen of the deck.
//!
//! The interface talks to it with one JSON object per line, like it does with
//! the helper.

mod cert;
mod guests;
mod hands;
mod screen;
mod web;

use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::watch;

use guests::{Guests, Known, Visitor};
use hands::Hands;
use screen::Screens;

/// The next one after that for the exchange of files.
const PORT: u16 = 8476;
const PAGES: &str = "/usr/share/pideck/remote";

/// To the interface.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum News {
    Ready {
        port: u16,
    },
    /// `port` or a message.
    Failed(String),
    /// For whoever comes for the first time. `key` is for the code a camera
    /// reads, both are good for one device.
    Code {
        code: String,
        key: String,
    },
    /// Nobody may try for this many seconds after too many wrong codes.
    Locked(u64),
    /// Who is there right now.
    Visitors(Vec<Visitor>),
    /// Who may come without a code.
    Known(Vec<Known>),
    /// `play-pause`, `next` or `previous`.
    Media(String),
    /// Percent up or down, 0 switches the sound off or on.
    Volume(i32),
    /// `home`, `menu` or `search`.
    Go(String),
    /// A text for the clipboard of the deck.
    Clip(String),
    /// The screen cannot be shown: `missing` or a message.
    NoScreen(String),
}

/// From the interface.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Order {
    /// One of `News::Known`.
    Forget(String),
    /// What the page shows, passed on as it is: `player`, `volume`, `clip` …
    Facts(serde_json::Value),
    /// Of the keyboard, such as `de` or `us(intl)`.
    Layout(String),
}

pub fn tell(news: &News) {
    let mut out = std::io::stdout().lock();
    let _ = serde_json::to_writer(&mut out, news)
        .map_err(std::io::Error::from)
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| out.flush());
}

/// Everything the connections share.
pub struct House {
    pages: PathBuf,
    name: String,
    guests: Guests,
    hands: Hands,
    screens: Screens,
    facts: watch::Sender<String>,
    counter: AtomicU64,
}

impl House {
    fn number(&self) -> u64 {
        self.counter.fetch_add(1, Ordering::Relaxed)
    }
}

/// Where certificate and known devices lie, only for this user.
fn own_place() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
        .context("HOME is not set")?;
    let place = base.join("pideck/remote");
    std::fs::create_dir_all(&place)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&place, std::fs::Permissions::from_mode(0o700))?;
    Ok(place)
}

pub fn run() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let result = runtime.block_on(serve());
    // Connections that are still open do not hold anything up.
    runtime.shutdown_background();
    if let Err(e) = &result {
        tell(&News::Failed(format!("{e:#}")));
    }
    result
}

async fn serve() -> Result<()> {
    let place = own_place()?;
    let name = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    let name = name.trim().to_owned();
    let port = std::env::var("PIDECK_REMOTE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(PORT);
    let tls = cert::acceptor(&place, &name)?;
    // Both versions of the protocol where the kernel has them.
    let listener = match TcpListener::bind(SocketAddr::from(([0u16; 8], port))).await {
        Ok(listener) => listener,
        Err(_) => match TcpListener::bind(SocketAddr::from(([0u8; 4], port))).await {
            Ok(listener) => listener,
            Err(e) => {
                eprintln!("port {port}: {e}");
                tell(&News::Failed("port".into()));
                return Ok(());
            }
        },
    };
    let house = Arc::new(House {
        pages: std::env::var_os("PIDECK_REMOTE_PAGES").map_or_else(|| PAGES.into(), PathBuf::from),
        name,
        guests: Guests::open(&place),
        hands: Hands::start(),
        screens: Screens::new()?,
        facts: watch::channel("{}".to_owned()).0,
        counter: AtomicU64::new(1),
    });
    tell(&News::Ready {
        port: listener.local_addr()?.port(),
    });
    house.guests.introduce();

    let mut orders = BufReader::new(tokio::io::stdin()).lines();
    loop {
        tokio::select! {
            line = orders.next_line() => match line? {
                // The interface is gone.
                None => break,
                Some(line) => match serde_json::from_str(&line) {
                    Ok(order) => obey(&house, order),
                    Err(e) => eprintln!("an order was not understood: {e}"),
                },
            },
            come = listener.accept() => match come {
                Ok((stream, from)) => {
                    let (house, tls) = (house.clone(), tls.clone());
                    tokio::spawn(async move {
                        // Browsers leave without a word all the time.
                        let _ = web::receive(house, tls, stream, from).await;
                    });
                }
                Err(e) => {
                    eprintln!("nobody can come in: {e}");
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            },
        }
    }
    house.screens.close().await;
    Ok(())
}

fn obey(house: &House, order: Order) {
    match order {
        Order::Forget(id) => house.guests.forget(&id),
        Order::Facts(facts) => {
            let _ = house.facts.send_replace(facts.to_string());
        }
        Order::Layout(layout) => {
            house.hands.speak(&layout);
            house.screens.speak(&layout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_speak_the_same() {
        for text in [
            r#"{"forget":"3f"}"#,
            r#"{"facts":{"player":{"title":"x"},"volume":40}}"#,
            r#"{"layout":"de"}"#,
        ] {
            assert!(serde_json::from_str::<Order>(text).is_ok(), "{text}");
        }
        let text = |news: &News| serde_json::to_string(news).unwrap();
        assert_eq!(
            text(&News::Ready { port: 8476 }),
            r#"{"ready":{"port":8476}}"#
        );
        assert_eq!(text(&News::Go("home".into())), r#"{"go":"home"}"#);
        assert_eq!(text(&News::Volume(-5)), r#"{"volume":-5}"#);
    }
}
