//! The few messages systemd wants from a service of type `notify`.

use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram};

fn send(message: &str) {
    let Some(target) = std::env::var_os("NOTIFY_SOCKET") else {
        return;
    };
    let target = target.to_string_lossy();
    let address = match target.strip_prefix('@') {
        Some(name) => SocketAddr::from_abstract_name(name),
        None => SocketAddr::from_pathname(&*target),
    };
    let result = address
        .and_then(|address| UnixDatagram::unbound()?.send_to_addr(message.as_bytes(), &address));
    if let Err(e) = result {
        tracing::warn!("cannot reach systemd: {e}");
    }
}

pub fn ready() {
    send("READY=1");
}

pub fn alive() {
    send("WATCHDOG=1");
}

pub fn stopping() {
    send("STOPPING=1");
}
