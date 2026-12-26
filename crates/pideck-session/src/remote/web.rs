//! Speaks with browsers: just enough of HTTP for one page, and the two
//! channels it opens.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::broadcast;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::frame::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};

use super::guests::{Entry, Visitor};
use super::hands::Deed;
use super::{House, News, tell};

type Stream = TlsStream<TcpStream>;
pub type Socket = WebSocketStream<Stream>;

const LONGEST_HEAD: usize = 16 * 1024;
const LONGEST_BODY: usize = 4 * 1024;
/// For whoever says nothing.
const PATIENCE: Duration = Duration::from_secs(20);
const COOKIE: &str = "pideck";
/// Codes of our own, so that the page can say what is the matter.
const MISSING: u16 = 4001;
const BROKEN: u16 = 4002;
const FORGOTTEN: u16 = 4003;

/// Only the own network and tunnels into it, whatever the router does.
fn is_near(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(a) => {
            let [first, second, ..] = a.octets();
            a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                // What providers and Tailscale use for networks of their own.
                || (first == 100 && (64..128).contains(&second))
        }
        IpAddr::V6(a) => {
            let first = a.segments()[0];
            a.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

#[derive(Debug, Default)]
struct Request {
    method: String,
    path: String,
    /// Names in small letters.
    headers: HashMap<String, String>,
}

impl Request {
    /// Nothing if it makes no sense.
    fn parse(head: &[u8]) -> Option<Self> {
        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut request = httparse::Request::new(&mut headers);
        if !request.parse(head).ok()?.is_complete() {
            return None;
        }
        let path = request.path?.split('?').next()?.to_owned();
        Some(Self {
            method: request.method?.to_owned(),
            path,
            headers: request
                .headers
                .iter()
                .filter_map(|h| {
                    let value = std::str::from_utf8(h.value).ok()?;
                    Some((h.name.to_ascii_lowercase(), value.trim().to_owned()))
                })
                .collect(),
        })
    }

    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }

    fn cookie(&self) -> Option<&str> {
        self.header("cookie")
            .split(';')
            .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
    }

    /// Pages of others may not use the browser of a guest.
    fn is_ours(&self) -> bool {
        self.header("origin").strip_prefix("https://") == Some(self.header("host"))
            && !self.header("host").is_empty()
    }

    fn wants(&self, header: &str, word: &str) -> bool {
        self.header(header)
            .split(',')
            .any(|w| w.trim().eq_ignore_ascii_case(word))
    }
}

struct Answer {
    status: &'static str,
    kind: &'static str,
    body: Vec<u8>,
    more: String,
}

impl Answer {
    fn new(status: &'static str, kind: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            kind,
            body: body.into(),
            more: String::new(),
        }
    }

    fn json(status: &'static str, value: &serde_json::Value) -> Self {
        Self::new(status, "application/json", value.to_string())
    }

    fn plain(status: &'static str) -> Self {
        Self::new(status, "text/plain; charset=utf-8", status)
    }

    async fn send(&self, stream: &mut Stream, keep: bool) -> Result<()> {
        let head = format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
             Cache-Control: no-cache\r\nX-Content-Type-Options: nosniff\r\n\
             Referrer-Policy: no-referrer\r\n\
             Content-Security-Policy: default-src 'self'; img-src 'self' data: blob:; \
             style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; \
             form-action 'none'\r\n\
             Connection: {}\r\n{}\r\n",
            self.status,
            self.kind,
            self.body.len(),
            if keep { "keep-alive" } else { "close" },
            self.more
        );
        stream.write_all(head.as_bytes()).await?;
        stream.write_all(&self.body).await?;
        stream.flush().await?;
        Ok(())
    }
}

/// The file for a path, only those of the page itself.
fn file_for(pages: &Path, path: &str) -> Option<(PathBuf, &'static str)> {
    let path = if path == "/" { "/index.html" } else { path };
    let name = path.strip_prefix('/')?;
    let plain = !name.is_empty()
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        });
    if !plain {
        return None;
    }
    let kind = match name.rsplit_once('.')?.1 {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webmanifest" => "application/manifest+json",
        "ttf" => "font/ttf",
        _ => return None,
    };
    Some((pages.join(name), kind))
}

#[derive(Deserialize)]
struct Knock {
    /// The code or the key.
    secret: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    stay: bool,
}

pub async fn receive(
    house: Arc<House>,
    tls: TlsAcceptor,
    stream: TcpStream,
    from: SocketAddr,
) -> Result<()> {
    if !is_near(from.ip()) {
        return Ok(());
    }
    // A pointer that waits for more data feels like glue.
    stream.set_nodelay(true)?;
    let mut first = [0];
    let read = tokio::time::timeout(PATIENCE, stream.peek(&mut first)).await??;
    if read == 0 {
        return Ok(());
    }
    // The first byte of TLS. Everybody else has typed the address without
    // its beginning.
    if first[0] != 0x16 {
        return tokio::time::timeout(PATIENCE, lead_to_tls(stream)).await?;
    }
    let mut stream = tokio::time::timeout(PATIENCE, tls.accept(stream)).await??;
    let mut text = Vec::new();
    loop {
        let Some(request) =
            tokio::time::timeout(PATIENCE, read_head(&mut stream, &mut text)).await??
        else {
            return Ok(());
        };
        if request.wants("upgrade", "websocket") {
            return upgrade(&house, stream, &request).await;
        }
        let length = match request.header("content-length") {
            "" => 0,
            text => text.parse().unwrap_or(usize::MAX),
        };
        if length > LONGEST_BODY || !request.header("transfer-encoding").is_empty() {
            return Answer::plain("413 Content Too Large")
                .send(&mut stream, false)
                .await;
        }
        while text.len() < length {
            let read = tokio::time::timeout(PATIENCE, stream.read_buf(&mut text)).await??;
            if read == 0 {
                return Ok(());
            }
        }
        let body: Vec<u8> = text.drain(..length).collect();
        let keep = !request.wants("connection", "close");
        answer(&house, &request, &body)
            .await
            .send(&mut stream, keep)
            .await?;
        if !keep {
            return Ok(());
        }
    }
}

async fn lead_to_tls(mut stream: TcpStream) -> Result<()> {
    let mut text = Vec::new();
    while !text.windows(4).any(|w| w == b"\r\n\r\n") {
        if text.len() > LONGEST_HEAD || stream.read_buf(&mut text).await? == 0 {
            return Ok(());
        }
    }
    let request = Request::parse(&text).context("not a request")?;
    let host = request.header("host");
    let plain = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c));
    if !plain {
        bail!("no name");
    }
    let answer = format!(
        "HTTP/1.1 307 Temporary Redirect\r\nLocation: https://{host}/\r\n\
         Content-Length: 0\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(answer.as_bytes()).await?;
    stream.shutdown().await?;
    Ok(())
}

/// Leaves in `text` what comes after it.
async fn read_head(stream: &mut Stream, text: &mut Vec<u8>) -> Result<Option<Request>> {
    loop {
        if let Some(end) = text.windows(4).position(|w| w == b"\r\n\r\n") {
            let head: Vec<u8> = text.drain(..end + 4).collect();
            return Ok(Some(Request::parse(&head).context("not a request")?));
        }
        if text.len() > LONGEST_HEAD {
            bail!("too long");
        }
        if stream.read_buf(text).await? == 0 {
            return Ok(None);
        }
    }
}

async fn answer(house: &House, request: &Request, body: &[u8]) -> Answer {
    let known = request.cookie().and_then(|token| house.guests.knows(token));
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/me") => match known {
            Some((_, name)) => Answer::json("200 OK", &json!({"name": name, "deck": house.name})),
            None => Answer::json("401 Unauthorized", &json!({"deck": house.name})),
        },
        ("POST", "/api/enter") if request.is_ours() => {
            let Ok(knock) = serde_json::from_slice::<Knock>(body) else {
                return Answer::plain("400 Bad Request");
            };
            match house.guests.enter(&knock.secret, &knock.name, knock.stay) {
                Entry::Welcome(token) => {
                    let mut answer = Answer::json("200 OK", &json!({"deck": house.name}));
                    let age = if knock.stay { "; Max-Age=31536000" } else { "" };
                    answer.more = format!(
                        "Set-Cookie: {COOKIE}={token}; Path=/; Secure; HttpOnly; SameSite=Strict{age}\r\n"
                    );
                    answer
                }
                Entry::Wrong => Answer::json("403 Forbidden", &json!({"wrong": true})),
                Entry::Closed(seconds) => {
                    Answer::json("429 Too Many Requests", &json!({"wait": seconds}))
                }
            }
        }
        ("POST", "/api/leave") if request.is_ours() => {
            if let Some((token, _)) = known {
                house.guests.forget(&token);
            }
            let mut answer = Answer::json("200 OK", &json!({}));
            answer.more = format!(
                "Set-Cookie: {COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0\r\n"
            );
            answer
        }
        ("GET" | "HEAD", path) => match file_for(&house.pages, path) {
            Some((file, kind)) => match tokio::fs::read(&file).await {
                Ok(bytes) => Answer::new("200 OK", kind, bytes),
                Err(_) => Answer::plain("404 Not Found"),
            },
            None => Answer::plain("404 Not Found"),
        },
        ("POST", _) => Answer::plain("403 Forbidden"),
        _ => Answer::plain("405 Method Not Allowed"),
    }
}

async fn upgrade(house: &Arc<House>, mut stream: Stream, request: &Request) -> Result<()> {
    let known = request.cookie().and_then(|token| house.guests.knows(token));
    let key = request.header("sec-websocket-key");
    let kind = match request.path.as_str() {
        "/ws/screen" => "screen",
        "/ws/hand" => "hand",
        _ => {
            return Answer::plain("404 Not Found")
                .send(&mut stream, false)
                .await;
        }
    };
    let Some((token, name)) = known.filter(|_| request.is_ours() && !key.is_empty()) else {
        return Answer::plain("401 Unauthorized")
            .send(&mut stream, false)
            .await;
    };
    let mut head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n",
        derive_accept_key(key.as_bytes())
    );
    if request.wants("sec-websocket-protocol", "binary") {
        head += "Sec-WebSocket-Protocol: binary\r\n";
    }
    head += "\r\n";
    stream.write_all(head.as_bytes()).await?;
    stream.flush().await?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(4 * 1024 * 1024))
        .max_frame_size(Some(4 * 1024 * 1024));
    let mut socket = WebSocketStream::from_raw_socket(stream, Role::Server, Some(config)).await;

    let number = house.number();
    let mut farewells = house.guests.farewells();
    house
        .guests
        .arrive(number, token.clone(), Visitor { name, kind });
    let forgotten = async {
        loop {
            match farewells.recv().await {
                Ok(gone) if gone == token => break,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
            }
        }
    };
    let result = tokio::select! {
        () = forgotten => Err(None),
        result = serve(house, &mut socket, kind, number) => result.map_err(Some),
    };
    house.guests.leave(number);
    house.hands.let_go(number);
    let (code, reason) = match result {
        Ok(()) => (CloseCode::Normal, String::new()),
        Err(None) => (CloseCode::from(FORGOTTEN), "forgotten".into()),
        Err(Some(e)) if kind == "screen" => {
            let text = format!("{e:#}");
            // Only what goes wrong here, not that somebody has left.
            if text == "missing" || text.contains("wayvnc") {
                tell(&News::NoScreen(text.clone()));
            }
            let code = if text == "missing" { MISSING } else { BROKEN };
            // There is only room for 123 bytes.
            (CloseCode::from(code), text.chars().take(60).collect())
        }
        Err(Some(_)) => (CloseCode::Normal, String::new()),
    };
    // Whoever has lost the network does not take it any more.
    let farewell = socket.close(Some(CloseFrame {
        code,
        reason: reason.into(),
    }));
    let _ = tokio::time::timeout(Duration::from_secs(3), farewell).await;
    Ok(())
}

async fn serve(
    house: &Arc<House>,
    socket: &mut Socket,
    kind: &'static str,
    number: u64,
) -> Result<()> {
    if kind == "screen" {
        return house.screens.show(socket).await;
    }
    let mut facts = house.facts.subscribe();
    facts.mark_changed();
    let mut pulse = tokio::time::interval(Duration::from_secs(15));
    let mut heard = tokio::time::Instant::now();
    loop {
        tokio::select! {
            message = socket.next() => {
                let Some(message) = message else { return Ok(()) };
                heard = tokio::time::Instant::now();
                match message? {
                    Message::Text(text) => hear(house, number, &text),
                    Message::Close(_) => return Ok(()),
                    _ => {}
                }
            }
            Ok(()) = facts.changed() => {
                let text = facts.borrow_and_update().clone();
                socket.send(Message::text(text)).await?;
            }
            _ = pulse.tick() => {
                // A phone that has left the house holds no key down forever.
                if heard.elapsed() > Duration::from_secs(45) {
                    return Ok(());
                }
                socket.send(Message::Ping(Vec::new().into())).await?;
            }
        }
    }
}

/// Everything that is no matter of keys and pointer goes to the interface.
#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
enum Wish {
    Media { a: String },
    Volume { v: i32 },
    Go { a: String },
    Clip { s: String },
}

/// Of a text for the clipboard, a book would hold up everything else.
const LONGEST_CLIP: usize = 256 * 1024;

fn hear(house: &House, number: u64, text: &str) {
    if let Ok(deed) = serde_json::from_str::<Deed>(text) {
        house.hands.act(number, deed);
        return;
    }
    match serde_json::from_str::<Wish>(text) {
        Ok(Wish::Media { a }) if ["play-pause", "next", "previous"].contains(&a.as_str()) => {
            tell(&News::Media(a));
        }
        Ok(Wish::Volume { v }) => tell(&News::Volume(v.clamp(-20, 20))),
        Ok(Wish::Go { a }) if ["home", "menu", "search"].contains(&a.as_str()) => {
            tell(&News::Go(a));
        }
        // The protocol of the screen has a clipboard as well, but it only
        // knows the letters of Western Europe.
        Ok(Wish::Clip { s }) if s.len() <= LONGEST_CLIP => tell(&News::Clip(s)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_own_network_comes_in() {
        let near = |text: &str| is_near(text.parse().unwrap());
        for yes in [
            "192.168.1.5",
            "10.0.0.2",
            "172.20.1.1",
            "127.0.0.1",
            "::1",
            "fe80::1",
            "fd00::5",
            "::ffff:192.168.1.5",
            "100.100.2.3",
        ] {
            assert!(near(yes), "{yes}");
        }
        for no in [
            "8.8.8.8",
            "172.32.0.1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
            "100.128.0.1",
        ] {
            assert!(!near(no), "{no}");
        }
    }

    #[test]
    fn serves_nothing_but_the_page() {
        let pages = Path::new("/pages");
        let file = |path: &str| file_for(pages, path).map(|(f, _)| f);
        assert_eq!(file("/"), Some("/pages/index.html".into()));
        assert_eq!(
            file("/novnc/core/rfb.js"),
            Some("/pages/novnc/core/rfb.js".into())
        );
        for bad in [
            "/../etc/passwd",
            "/a/../../b.js",
            "//etc/passwd",
            "/.hidden.js",
            "/%2e%2e/x.js",
            "/x",
            "/x.pem",
            "",
            "/a\\b.js",
        ] {
            assert_eq!(file(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_what_browsers_send() {
        let text = "GET /ws/hand?x=1 HTTP/1.1\r\nHost: 192.168.1.20:8476\r\n\
            Origin: https://192.168.1.20:8476\r\nConnection: keep-alive, Upgrade\r\n\
            Upgrade: WebSocket\r\nCookie: a=b; pideck=0123; c=d\r\n\r\n";
        let request = Request::parse(text.as_bytes()).unwrap();
        assert_eq!(request.path, "/ws/hand");
        assert_eq!(request.cookie(), Some("0123"));
        assert!(request.is_ours() && request.wants("upgrade", "websocket"));
        let other = text.replace(
            "Origin: https://192.168.1.20:8476",
            "Origin: https://evil.example",
        );
        assert!(!Request::parse(other.as_bytes()).unwrap().is_ours());
        assert!(!Request::parse(b"GET / HTTP/1.1\r\n\r\n").unwrap().is_ours());
        assert!(Request::parse(b"nonsense\r\n\r\n").is_none());
    }
}
