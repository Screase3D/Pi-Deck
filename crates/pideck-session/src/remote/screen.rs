//! The screen for a browser. wayvnc shows it, noVNC in the browser draws it,
//! and this carries the bytes between them. wayvnc only runs while somebody is
//! looking, and nobody but this user can reach it.
//!
//! It may stop answering without ending. Whoever came after that would wait for
//! a picture forever, so it is asked for a sign of life all the time and gets
//! replaced if there is none.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::Mutex as Quick;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tokio::time::{Instant, timeout};

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use super::web::Socket;

/// The first words of the protocol come at once.
const GREETING: Duration = Duration::from_secs(4);
const START: Duration = Duration::from_secs(8);
const PULSE: Duration = Duration::from_secs(5);
/// A browser answers every pulse. One that says nothing for so long has lost
/// the network without a word.
const SILENCE: Duration = Duration::from_secs(40);
/// A busy computer may let one question go unanswered.
const MISSED: u32 = 3;
/// More than all the greetings of the protocol together, less than a picture.
const PICTURE: usize = 256;
const FIRST_PICTURE: Duration = Duration::from_secs(12);

struct Inner {
    child: Option<Child>,
    users: u32,
}

#[derive(Clone)]
pub struct Screens {
    place: PathBuf,
    layout: Arc<Quick<String>>,
    inner: Arc<Mutex<Inner>>,
}

/// `de(nodeadkeys)` is `de-nodeadkeys` for wayvnc.
fn spoken(layout: &str) -> Option<String> {
    let first = layout.split(',').next()?.trim();
    let plain = !first.is_empty()
        && first
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-()".contains(c));
    plain.then(|| first.replace('(', "-").replace(')', ""))
}

impl Screens {
    pub fn new() -> Result<Self> {
        let place = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .context("XDG_RUNTIME_DIR is not set")?
            .join("pideck/remote");
        std::fs::create_dir_all(&place)?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&place, std::fs::Permissions::from_mode(0o700))?;
        Ok(Self {
            place,
            layout: Arc::default(),
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                users: 0,
            })),
        })
    }

    pub fn speak(&self, layout: &str) {
        if let Ok(mut own) = self.layout.lock() {
            *own = spoken(layout).unwrap_or_default();
        }
    }

    fn begin(&self) -> Result<Child> {
        let socket = self.place.join("screen");
        let _ = std::fs::remove_file(&socket);
        // Otherwise it would read what somebody has set up for a VNC program,
        // with passwords and an address in the network.
        let config = self.place.join("empty");
        std::fs::write(&config, "")?;
        let mut command = Command::new("wayvnc");
        command
            .arg("--config")
            .arg(&config)
            .arg("--socket")
            .arg(self.place.join("control"))
            .args(["--max-fps", "30", "--unix-socket"]);
        let layout = self.layout.lock().map(|l| l.clone()).unwrap_or_default();
        if !layout.is_empty() {
            command.arg("--keyboard").arg(layout);
        }
        command
            .arg(&socket)
            .stdin(Stdio::null())
            // The interface reads our output.
            .stdout(Stdio::null())
            .kill_on_drop(true);
        match command.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => bail!("missing"),
            other => other.context("wayvnc"),
        }
    }

    /// The connection, and what has already been read from it.
    async fn enter(&self) -> Result<(UnixStream, Vec<u8>)> {
        let mut inner = self.inner.lock().await;
        let running = match &mut inner.child {
            None => false,
            Some(child) => child.try_wait()?.is_none(),
        };
        if running {
            if let Ok(come) = self.knock().await {
                inner.users += 1;
                return Ok(come);
            }
            eprintln!("wayvnc runs but does not answer, it begins anew");
            replace(&mut inner).await;
        }
        inner.child = Some(self.begin()?);
        let begun = Instant::now();
        while begun.elapsed() < START {
            if let Ok(come) = self.knock().await {
                inner.users += 1;
                return Ok(come);
            }
            let end = match &mut inner.child {
                Some(child) => child.try_wait()?,
                None => None,
            };
            if let Some(end) = end {
                inner.child = None;
                bail!("wayvnc: {end}");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        replace(&mut inner).await;
        bail!("wayvnc does not answer")
    }

    async fn knock(&self) -> Result<(UnixStream, Vec<u8>)> {
        let mut stream = UnixStream::connect(self.place.join("screen")).await?;
        let mut words = vec![0; 64];
        // The kernel lets everybody in, also if nobody is awake behind the door.
        let read = timeout(GREETING, stream.read(&mut words)).await??;
        if !words[..read].starts_with(b"RFB ") {
            bail!("no greeting");
        }
        words.truncate(read);
        Ok((stream, words))
    }

    async fn leave(&self) {
        let mut inner = self.inner.lock().await;
        inner.users = inner.users.saturating_sub(1);
        // At once, so loading the page again always helps.
        if inner.users == 0 {
            end(&mut inner).await;
        }
    }

    async fn child(&self) -> Option<u32> {
        self.inner.lock().await.child.as_ref()?.id()
    }

    /// Only the one that was meant, there may be another one by now.
    async fn give_up(&self, child: Option<u32>) {
        let mut inner = self.inner.lock().await;
        if child.is_some() && inner.child.as_ref().and_then(Child::id) == child {
            replace(&mut inner).await;
        }
    }

    /// Whether anybody is awake in there. Pictures say little about that, there
    /// are none as long as nothing moves.
    async fn ask(&self) -> Result<()> {
        let question = async {
            let mut control = UnixStream::connect(self.place.join("control")).await?;
            control.write_all(b"{\"method\":\"version\"}\n").await?;
            let mut words = [0; 256];
            if control.read(&mut words).await? == 0 {
                bail!("no answer");
            }
            anyhow::Ok(())
        };
        timeout(GREETING, question).await?
    }

    /// Ends when nobody is awake any more.
    async fn watch(&self) {
        let mut missed = 0;
        while missed < MISSED {
            // A doubt is settled quickly.
            tokio::time::sleep(if missed == 0 { PULSE } else { PULSE / 5 }).await;
            missed = match self.ask().await {
                Ok(()) => 0,
                Err(_) => missed + 1,
            };
        }
    }

    pub async fn close(&self) {
        end(&mut *self.inner.lock().await).await;
    }

    /// Until one side has had enough.
    pub async fn show(&self, socket: &mut Socket) -> Result<()> {
        let (stream, words) = self.enter().await?;
        let _seat = Seat(self.clone());
        let child = self.child().await;
        let result = tokio::select! {
            result = carry(socket, stream, words) => result,
            () = self.watch() => Err(Stuck.into()),
        };
        if result.as_ref().is_err_and(|e| e.is::<Stuck>()) {
            eprintln!("wayvnc does not answer any more, it begins anew");
            self.give_up(child).await;
        }
        result
    }
}

/// Somebody who looks. Who is forgotten in the middle has left too, so this
/// does not wait for the end of [`Screens::show`].
struct Seat(Screens);

impl Drop for Seat {
    fn drop(&mut self) {
        let screens = self.0.clone();
        tokio::spawn(async move { screens.leave().await });
    }
}

/// The browser comes back by itself and finds a new one.
#[derive(Debug)]
struct Stuck;

impl std::fmt::Display for Stuck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("stuck")
    }
}

impl std::error::Error for Stuck {}

/// Without asking, it would not hear it.
async fn replace(inner: &mut Inner) {
    if let Some(mut child) = inner.child.take() {
        let _ = timeout(Duration::from_secs(2), child.kill()).await;
    }
}

/// Politely first, it takes its virtual keyboard along.
async fn end(inner: &mut Inner) {
    let Some(mut child) = inner.child.take() else {
        return;
    };
    if let Some(id) = child
        .id()
        .and_then(|id| rustix::process::Pid::from_raw(id as i32))
    {
        let _ = rustix::process::kill_process(id, rustix::process::Signal::TERM);
    }
    if timeout(Duration::from_secs(1), child.wait()).await.is_err() {
        let _ = timeout(Duration::from_secs(2), child.kill()).await;
    }
}

async fn carry(socket: &mut Socket, stream: UnixStream, words: Vec<u8>) -> Result<()> {
    let (mut from_deck, mut to_deck) = stream.into_split();
    let (mut to_browser, mut from_browser) = socket.split();
    let begun = Instant::now();
    // In seconds since then.
    let heard = AtomicU64::new(0);
    let brought = AtomicUsize::new(words.len());
    // Two directions at once, a large picture does not hold up the pointer.
    let out = async {
        to_browser.send(Message::binary(words)).await?;
        let mut pulse = tokio::time::interval(PULSE);
        let mut block = vec![0; 64 * 1024];
        loop {
            tokio::select! {
                read = from_deck.read(&mut block) => {
                    let read = read?;
                    if read == 0 {
                        return anyhow::Ok(());
                    }
                    brought.fetch_add(read, Ordering::Relaxed);
                    to_browser
                        .send(Message::binary(block[..read].to_vec()))
                        .await?;
                }
                _ = pulse.tick() => {
                    to_browser.send(Message::Ping(Vec::new().into())).await?;
                }
            }
        }
    };
    let inwards = async {
        while let Some(message) = from_browser.next().await {
            heard.store(begun.elapsed().as_secs(), Ordering::Relaxed);
            match message? {
                Message::Binary(data) => to_deck.write_all(&data).await?,
                Message::Close(_) => break,
                _ => {}
            }
        }
        anyhow::Ok(())
    };
    // For what neither of them notices while it waits for the other side.
    let doubt = async {
        loop {
            tokio::time::sleep(PULSE).await;
            let last = Duration::from_secs(heard.load(Ordering::Relaxed));
            if begun.elapsed().saturating_sub(last) > SILENCE {
                return anyhow::Ok(());
            }
            // Awake, but it has never got hold of a picture.
            if brought.load(Ordering::Relaxed) < PICTURE && begun.elapsed() > FIRST_PICTURE {
                return Err(Stuck.into());
            }
        }
    };
    tokio::select! {
        end = out => end,
        end = inwards => end,
        end = doubt => end,
    }
}

#[cfg(test)]
mod tests {
    use super::spoken;

    #[test]
    fn names_the_layout_the_way_wayvnc_wants_it() {
        assert_eq!(spoken("de").as_deref(), Some("de"));
        assert_eq!(
            spoken("de(nodeadkeys),us").as_deref(),
            Some("de-nodeadkeys")
        );
        assert_eq!(spoken(""), None);
        assert_eq!(spoken("--config=/x"), None);
    }
}
