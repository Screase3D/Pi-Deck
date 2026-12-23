//! What other programs reach over D-Bus: the place for messages.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use anyhow::{Context, Result};
use zbus::blocking::Connection;
use zbus::interface;
use zbus::zvariant::OwnedValue;

use crate::notices::{Notice, find_icon, plain};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

pub enum Call {
    Notify(Notice),
    Close(u32),
}

/// Why a message is gone, in the numbers of the specification.
#[derive(Clone, Copy, Debug)]
pub enum Ended {
    Expired = 1,
    Dismissed = 2,
    Closed = 3,
}

/// Passes calls to the loop and wakes it up.
#[derive(Clone)]
struct Inbox {
    calls: Sender<Call>,
    bell: std::sync::Arc<UnixStream>,
}

impl Inbox {
    fn send(&self, call: Call) {
        if self.calls.send(call).is_ok() {
            let _ = (&*self.bell).write(&[1]);
        }
    }
}

/// The end of the loop.
pub struct Calls {
    calls: Receiver<Call>,
    pub bell: UnixStream,
}

impl Calls {
    pub fn take(&mut self) -> Vec<Call> {
        let mut rest = [0; 64];
        while self.bell.read(&mut rest).is_ok_and(|n| n == rest.len()) {}
        self.calls.try_iter().collect()
    }
}

struct Server {
    inbox: Inbox,
    last: AtomicU32,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id > 0 {
            replaces_id
        } else {
            self.last.fetch_add(1, Ordering::Relaxed) + 1
        };
        let text = |key: &str| {
            let value = hints.get(key)?.downcast_ref::<zbus::zvariant::Str>().ok()?;
            Some(value.to_string())
        };
        let program = text("desktop-entry").unwrap_or_default();
        let picture = ["image-path", "image_path"]
            .into_iter()
            .filter_map(text)
            .chain([app_icon, program.clone()])
            .find_map(|name| find_icon(&name));
        let urgency = hints.get("urgency").and_then(|v| u8::try_from(v).ok());
        self.inbox.send(Call::Notify(Notice {
            id,
            app: if app_name.is_empty() {
                summary.clone()
            } else {
                app_name
            },
            program,
            title: plain(&summary),
            text: plain(&body),
            icon: picture,
            actions: actions
                .chunks_exact(2)
                .map(|pair| (pair[0].clone(), pair[1].clone()))
                .collect(),
            critical: urgency == Some(2),
            time: u64::try_from(expire_timeout)
                .ok()
                .map(Duration::from_millis),
        }));
        id
    }

    async fn close_notification(&self, id: u32) {
        self.inbox.send(Call::Close(id));
    }

    async fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["actions", "body", "icon-static"]
    }

    async fn get_server_information(
        &self,
    ) -> (&'static str, &'static str, &'static str, &'static str) {
        ("Pi-Deck", "Screase3D", env!("CARGO_PKG_VERSION"), "1.2")
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

/// Tells programs what became of their messages.
pub struct Reply(Connection);

impl Reply {
    fn emit<B: serde::Serialize + zbus::zvariant::DynamicType>(&self, signal: &str, body: &B) {
        if let Err(e) = self.0.emit_signal(None::<&str>, PATH, NAME, signal, body) {
            eprintln!("{signal}: {e}");
        }
    }

    pub fn closed(&self, id: u32, why: Ended) {
        self.emit("NotificationClosed", &(id, why as u32));
    }

    pub fn chosen(&self, id: u32, action: &str) {
        self.emit("ActionInvoked", &(id, action));
    }
}

/// Calls arrive as long as the connection in the answer lives.
pub fn open() -> Result<(Calls, Reply)> {
    let (sender, receiver) = channel();
    let (ours, theirs) = UnixStream::pair()?;
    ours.set_nonblocking(true)?;
    theirs.set_nonblocking(true)?;
    let server = Server {
        inbox: Inbox {
            calls: sender,
            bell: theirs.into(),
        },
        last: AtomicU32::new(0),
    };
    let connection = zbus::blocking::connection::Builder::session()?
        .serve_at(PATH, server)?
        .name(NAME)?
        .build()
        .context("somebody else already shows messages")?;
    let calls = Calls {
        calls: receiver,
        bell: ours,
    };
    Ok((calls, Reply(connection)))
}
