//! What was copied. The compositor forgets it as soon as the program it came
//! from ends, so the helper offers the last text again. It also tells the
//! interface about every text, which keeps the last ones for the user.
//!
//! Only text, and nothing a password manager marks as secret.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::pipe::{PipeFlags, pipe_with};
use wayland_client::backend::ObjectId;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self as device, ZwlrDataControlDeviceV1},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
    zwlr_data_control_offer_v1::{self as offer, ZwlrDataControlOfferV1},
    zwlr_data_control_source_v1::{self as source, ZwlrDataControlSourceV1},
};

use crate::link::{News, tell};
use crate::screen::State;

/// More than that is a file rather than something to paste.
const MOST: u64 = 200_000;
/// A program that offers something but does not hand it over.
const PATIENCE: Duration = Duration::from_secs(2);
/// Until the window is in front and listens.
const SETTLE: Duration = Duration::from_millis(250);
/// Some programs take their old text away right before they offer a new one.
const PAUSE: Duration = Duration::from_millis(400);
/// Says that something comes from here.
const OWN: &str = "application/x-pideck-clip";
/// Password managers add this one.
const SECRET: &str = "x-kde-passwordManagerHint";
const TEXT: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "TEXT",
    "STRING",
];

#[derive(Default)]
pub struct Clips {
    manager: Option<ZwlrDataControlManagerV1>,
    device: Option<ZwlrDataControlDeviceV1>,
    /// Kinds of every offer that is there.
    offers: HashMap<ObjectId, Vec<String>>,
    last: Arc<Mutex<Option<String>>>,
    /// When to offer the last text again, because nobody offers any.
    empty: Option<Instant>,
    /// When to press the keys that paste, and whether for a terminal.
    paste: Option<(Instant, bool)>,
}

impl Clips {
    pub fn new(manager: Option<ZwlrDataControlManagerV1>) -> Self {
        Self {
            manager,
            ..Self::default()
        }
    }

    pub fn next(&self) -> Option<Instant> {
        self.empty
            .into_iter()
            .chain(self.paste.map(|(when, _)| when))
            .min()
    }
}

/// The best kind of text among those that are offered.
fn choose(kinds: &[String]) -> Option<&'static str> {
    if kinds.iter().any(|k| k == OWN || k == SECRET) {
        return None;
    }
    TEXT.into_iter().find(|t| kinds.iter().any(|k| k == t))
}

/// Until the other side is done, but not for ever.
fn receive(from: OwnedFd) -> Option<String> {
    let until = Instant::now() + PATIENCE;
    let mut from = File::from(from);
    let mut bytes = Vec::new();
    let mut block = [0; 8192];
    loop {
        let rest = until.checked_duration_since(Instant::now())?;
        let time = Timespec {
            tv_sec: rest.as_secs() as i64,
            tv_nsec: rest.subsec_nanos().into(),
        };
        let mut waiting = [PollFd::from_borrowed_fd(from.as_fd(), PollFlags::IN)];
        if poll(&mut waiting, Some(&time)).ok()? == 0 {
            return None;
        }
        match from.read(&mut block).ok()? {
            0 => break,
            n => bytes.extend_from_slice(&block[..n]),
        }
        if bytes.len() as u64 > MOST {
            return None;
        }
    }
    let text = String::from_utf8(bytes).ok()?;
    (!text.trim().is_empty()).then_some(text)
}

impl State {
    pub fn watch_clips(&mut self) {
        if let Some(manager) = &self.clips.manager {
            self.clips.device = Some(manager.get_data_device(self.seat(), &self.q, ()));
        }
    }

    /// Offers a text to all programs.
    pub fn copy_text(&mut self, text: String) {
        let (Some(manager), Some(device)) = (&self.clips.manager, &self.clips.device) else {
            return;
        };
        let source = manager.create_data_source(&self.q, Arc::from(text.as_str()));
        for kind in TEXT.into_iter().chain([OWN]) {
            source.offer(kind.into());
        }
        device.set_selection(Some(&source));
        *self.clips.last.lock().unwrap() = Some(text);
    }

    /// Puts it into the window, as if the user had pressed the keys.
    pub fn paste_text(&mut self, text: String, window: u32, terminal: bool) {
        self.copy_text(text);
        self.activate(window);
        self.clips.paste = Some((Instant::now() + SETTLE, terminal));
    }

    pub fn clips_tick(&mut self, now: Instant) {
        const V: u32 = 47;
        const SHIFT: u32 = 1;
        const CONTROL: u32 = 1 << 2;
        if self.clips.empty.take_if(|when| *when <= now).is_some() {
            let last = self.clips.last.lock().unwrap().clone();
            if let Some(last) = last {
                self.copy_text(last);
            }
        }
        let Some((_, terminal)) = self.clips.paste.take_if(|(when, _)| *when <= now) else {
            return;
        };
        // Not into the interface, if the window has gone meanwhile.
        if self.window_in_front().is_some() {
            self.press(if terminal { CONTROL | SHIFT } else { CONTROL }, V);
        }
    }

    fn selection(&mut self, chosen: Option<&ZwlrDataControlOfferV1>) {
        let Some(chosen) = chosen else {
            // The program that had it is gone.
            self.clips.empty = Some(Instant::now() + PAUSE);
            return;
        };
        self.clips.empty = None;
        let kinds = self.clips.offers.get(&chosen.id());
        let Some(kind) = kinds.and_then(|k| choose(k)) else {
            return;
        };
        let Ok((from, to)) = pipe_with(PipeFlags::CLOEXEC) else {
            return;
        };
        chosen.receive(kind.into(), to.as_fd());
        let last = self.clips.last.clone();
        std::thread::spawn(move || {
            if let Some(text) = receive(from) {
                tell(&News::Clip(text.clone()));
                *last.lock().unwrap() = Some(text);
            }
        });
    }
}

impl Dispatch<ZwlrDataControlDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrDataControlDeviceV1,
        event: device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            device::Event::DataOffer { id } => {
                state.clips.offers.insert(id.id(), Vec::new());
            }
            device::Event::Selection { id } => {
                state.selection(id.as_ref());
                // Only the current one is still good for something.
                let now = id.map(|i| i.id());
                state
                    .clips
                    .offers
                    .retain(|known, _| Some(known) == now.as_ref());
            }
            device::Event::Finished => state.clips.device = None,
            _ => {}
        }
    }

    event_created_child!(State, ZwlrDataControlDeviceV1, [
        device::EVT_DATA_OFFER_OPCODE => (ZwlrDataControlOfferV1, ()),
    ]);
}

impl Dispatch<ZwlrDataControlOfferV1, ()> for State {
    fn event(
        state: &mut Self,
        one: &ZwlrDataControlOfferV1,
        event: offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event {
            state
                .clips
                .offers
                .entry(one.id())
                .or_default()
                .push(mime_type);
        }
    }
}

impl Dispatch<ZwlrDataControlSourceV1, Arc<str>> for State {
    fn event(
        _: &mut Self,
        one: &ZwlrDataControlSourceV1,
        event: source::Event,
        text: &Arc<str>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            source::Event::Send { fd, .. } => {
                let text = text.clone();
                // The other side may read as slowly as it likes.
                std::thread::spawn(move || {
                    let _ = File::from(fd).write_all(text.as_bytes());
                });
            }
            source::Event::Cancelled => one.destroy(),
            _ => {}
        }
    }
}

delegate_noop!(State: ignore ZwlrDataControlManagerV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_text_but_no_secrets() {
        let kinds = |k: &[&str]| k.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            choose(&kinds(&["text/html", "text/plain", TEXT[0]])),
            Some(TEXT[0])
        );
        assert_eq!(choose(&kinds(&["image/png"])), None);
        assert_eq!(choose(&kinds(&[TEXT[0], SECRET])), None);
        assert_eq!(choose(&kinds(&[TEXT[0], OWN])), None);
    }

    #[test]
    fn reads_what_comes_through_the_pipe() {
        let send = |text: &str| {
            let (from, to) = pipe_with(PipeFlags::CLOEXEC).unwrap();
            let bytes = text.as_bytes().to_vec();
            let writer = std::thread::spawn(move || {
                let _ = File::from(to).write_all(&bytes);
            });
            let got = receive(from);
            writer.join().unwrap();
            got
        };
        assert_eq!(send("a word").as_deref(), Some("a word"));
        assert_eq!(send(" \n"), None);
        assert_eq!(send(&"x".repeat(MOST as usize + 10_000)), None);
    }
}
