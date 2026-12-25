//! The screen for a browser. wayvnc shows it, noVNC in the browser draws it,
//! and this carries the bytes between them. wayvnc only runs while somebody is
//! looking, and nobody but this user can reach it.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::Mutex as Quick;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use super::web::Socket;

/// How long it goes on after the last one has left, somebody may only have
/// loaded the page again.
const REST: Duration = Duration::from_secs(20);

struct Inner {
    child: Option<Child>,
    users: u32,
    /// Grows with everybody who comes, so that an old farewell does not end
    /// what somebody else has begun.
    turn: u64,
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
                turn: 0,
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

    async fn enter(&self) -> Result<UnixStream> {
        let mut inner = self.inner.lock().await;
        let ended = match &mut inner.child {
            None => true,
            Some(child) => child.try_wait()?.is_some(),
        };
        if ended {
            inner.child = Some(self.begin()?);
        }
        let socket = self.place.join("screen");
        for _ in 0..60 {
            if let Ok(stream) = UnixStream::connect(&socket).await {
                inner.users += 1;
                inner.turn += 1;
                return Ok(stream);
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
        inner.child = None;
        bail!("wayvnc does not answer")
    }

    async fn leave(&self) {
        let turn = {
            let mut inner = self.inner.lock().await;
            inner.users = inner.users.saturating_sub(1);
            if inner.users > 0 {
                return;
            }
            inner.turn
        };
        let this = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(REST).await;
            let mut inner = this.inner.lock().await;
            if inner.users == 0 && inner.turn == turn {
                end(&mut inner).await;
            }
        });
    }

    pub async fn close(&self) {
        end(&mut *self.inner.lock().await).await;
    }

    /// Until one side has had enough.
    pub async fn show(&self, socket: &mut Socket) -> Result<()> {
        let stream = self.enter().await?;
        let _seat = Seat(self.clone());
        carry(socket, stream).await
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
    if tokio::time::timeout(Duration::from_secs(2), child.wait())
        .await
        .is_err()
    {
        let _ = child.kill().await;
    }
}

async fn carry(socket: &mut Socket, stream: UnixStream) -> Result<()> {
    let (mut from_deck, mut to_deck) = stream.into_split();
    let (mut to_browser, mut from_browser) = socket.split();
    // Two directions at once, a large picture does not hold up the pointer.
    let out = async {
        let mut block = vec![0; 64 * 1024];
        loop {
            let read = from_deck.read(&mut block).await?;
            if read == 0 {
                return anyhow::Ok(());
            }
            to_browser
                .send(Message::binary(block[..read].to_vec()))
                .await?;
        }
    };
    let inwards = async {
        while let Some(message) = from_browser.next().await {
            match message? {
                Message::Binary(data) => to_deck.write_all(&data).await?,
                Message::Close(_) => break,
                _ => {}
            }
        }
        anyhow::Ok(())
    };
    tokio::select! {
        end = out => end,
        end = inwards => end,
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
