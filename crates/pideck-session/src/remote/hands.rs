//! What a phone does on the deck. Pointer, keys and controller are devices the
//! kernel makes, so they work like real ones, also in games. Text is typed by
//! wtype, which knows letters no layout has.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};

use evdev::uinput::VirtualDevice;
use evdev::{AbsoluteAxisCode as A, EventType, InputEvent, KeyCode, RelativeAxisCode as R};
use serde::Deserialize;

use crate::gamepad::{self, keyboard_and_mouse};
use crate::pad;

const KEYS_NAME: &str = "Pi-Deck phone as keyboard and mouse";
const PAD_NAME: &str = "Pi-Deck phone";
/// More than anybody types at once, but not a book.
const LONGEST_TEXT: usize = 8 * 1024;

/// What the page sends. Everything has bounds, whoever sends it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum Deed {
    Move {
        x: f32,
        y: f32,
    },
    /// Notches, may be parts of one.
    Scroll {
        x: f32,
        y: f32,
    },
    /// `left`, `right` or `middle`.
    Button {
        b: String,
        d: bool,
    },
    /// Such as `enter` or `ctrl+c`, pressed and let go.
    Tap {
        k: String,
    },
    Text {
        s: String,
    },
    Pad(PadState),
    /// The page does not show the controller any more.
    PadGone,
}

/// Everything about the controller at once, so nothing can get stuck.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PadState {
    /// Names of the buttons that are down.
    pub b: Vec<String>,
    /// Sticks, -1 to 1.
    pub l: (f32, f32),
    pub r: (f32, f32),
    /// Triggers, 0 to 1.
    pub p: (f32, f32),
}

enum Task {
    Do(u64, Deed),
    /// This one has left, whatever it holds is let go.
    Gone(u64),
    Layout(String),
}

pub struct Hands {
    tasks: Sender<Task>,
}

impl Hands {
    /// The devices appear with the first thing somebody does.
    pub fn start() -> Self {
        let (tasks, waiting) = channel();
        let spawned = std::thread::Builder::new()
            .name("hands".into())
            .spawn(move || work(&waiting));
        if let Err(e) = spawned {
            eprintln!("phones can only look: {e}");
        }
        Self { tasks }
    }

    pub fn act(&self, guest: u64, deed: Deed) {
        let _ = self.tasks.send(Task::Do(guest, deed));
    }

    pub fn let_go(&self, guest: u64) {
        let _ = self.tasks.send(Task::Gone(guest));
    }

    pub fn speak(&self, layout: &str) {
        let _ = self.tasks.send(Task::Layout(layout.to_owned()));
    }
}

#[derive(Default)]
struct Work {
    keys: Option<VirtualDevice>,
    /// It did not work, no need to say so again and again.
    refused: bool,
    layout: String,
    held: HashMap<u64, Vec<KeyCode>>,
    rest: Remainder,
    pads: HashMap<u64, (VirtualDevice, PadState)>,
}

/// What is left of a movement below one pixel.
#[derive(Default)]
struct Remainder {
    pointer: (f32, f32),
    wheel: (f32, f32),
    fine: (i32, i32),
}

fn whole(rest: &mut f32, more: f32) -> i32 {
    *rest += if more.is_finite() { more } else { 0.0 };
    *rest = rest.clamp(-4000.0, 4000.0);
    let whole = rest.trunc();
    *rest -= whole;
    whole as i32
}

fn relative(code: R, value: i32) -> Option<InputEvent> {
    (value != 0).then(|| InputEvent::new(EventType::RELATIVE.0, code.0, value))
}

impl Remainder {
    fn go(&mut self, x: f32, y: f32) -> Vec<InputEvent> {
        [
            relative(R::REL_X, whole(&mut self.pointer.0, x)),
            relative(R::REL_Y, whole(&mut self.pointer.1, y)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn turn(&mut self, x: f32, y: f32) -> Vec<InputEvent> {
        // A notch has 120 fine steps.
        let x = whole(&mut self.wheel.0, x * 120.0);
        let y = whole(&mut self.wheel.1, y * 120.0);
        self.fine.0 += x;
        self.fine.1 += y;
        let notches = (self.fine.0 / 120, self.fine.1 / 120);
        self.fine.0 %= 120;
        self.fine.1 %= 120;
        [
            relative(R::REL_HWHEEL_HI_RES, x),
            relative(R::REL_WHEEL_HI_RES, y),
            relative(R::REL_HWHEEL, notches.0),
            relative(R::REL_WHEEL, notches.1),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

fn press(key: KeyCode, down: bool) -> InputEvent {
    InputEvent::new(EventType::KEY.0, key.0, down.into())
}

const PAD_KEYS: [(&str, KeyCode); 11] = [
    ("south", KeyCode::BTN_SOUTH),
    ("east", KeyCode::BTN_EAST),
    // The kernel calls them by their letters on this controller.
    ("west", KeyCode::BTN_NORTH),
    ("north", KeyCode::BTN_WEST),
    ("l1", KeyCode::BTN_TL),
    ("r1", KeyCode::BTN_TR),
    ("select", KeyCode::BTN_SELECT),
    ("start", KeyCode::BTN_START),
    ("guide", KeyCode::BTN_MODE),
    ("l3", KeyCode::BTN_THUMBL),
    ("r3", KeyCode::BTN_THUMBR),
];

/// The difference between two states of the controller.
fn change(old: &PadState, new: &PadState) -> Vec<InputEvent> {
    let mut events = Vec::new();
    let has = |state: &PadState, name: &str| state.b.iter().any(|b| b == name);
    for (name, key) in PAD_KEYS {
        let (was, is) = (has(old, name), has(new, name));
        if was != is {
            events.push(press(key, is));
        }
    }
    let stick = |v: f32| {
        let v = if v.is_finite() { v } else { 0.0 };
        (v.clamp(-1.0, 1.0) * 32767.0) as i32
    };
    let trigger = |v: f32| {
        let v = if v.is_finite() { v } else { 0.0 };
        (v.clamp(0.0, 1.0) * 255.0) as i32
    };
    let way = |state: &PadState, less: &str, more: &str| {
        i32::from(has(state, more)) - i32::from(has(state, less))
    };
    let axes = |state: &PadState| {
        [
            (A::ABS_X, stick(state.l.0)),
            (A::ABS_Y, stick(state.l.1)),
            (A::ABS_RX, stick(state.r.0)),
            (A::ABS_RY, stick(state.r.1)),
            (A::ABS_Z, trigger(state.p.0)),
            (A::ABS_RZ, trigger(state.p.1)),
            (A::ABS_HAT0X, way(state, "left", "right")),
            (A::ABS_HAT0Y, way(state, "up", "down")),
        ]
    };
    for ((axis, was), (_, is)) in axes(old).into_iter().zip(axes(new)) {
        if was != is {
            events.push(InputEvent::new(EventType::ABSOLUTE.0, axis.0, is));
        }
    }
    events
}

fn work(waiting: &Receiver<Task>) {
    let mut work = Work::default();
    while let Ok(task) = waiting.recv() {
        match task {
            Task::Layout(layout) => work.layout = layout,
            Task::Gone(guest) => {
                let held = work.held.remove(&guest).unwrap_or_default();
                let events: Vec<_> = held.into_iter().map(|key| press(key, false)).collect();
                work.emit(&events);
                work.pads.remove(&guest);
            }
            Task::Do(guest, deed) => work.act(guest, deed),
        }
    }
}

impl Work {
    fn emit(&mut self, events: &[InputEvent]) {
        if events.is_empty() || self.refused {
            return;
        }
        if self.keys.is_none() {
            match keyboard_and_mouse(KEYS_NAME) {
                Ok(device) => {
                    self.keys = Some(device);
                    // The compositor has to notice it first.
                    std::thread::sleep(std::time::Duration::from_millis(300));
                }
                Err(e) => {
                    self.refused = true;
                    eprintln!("phones can only look: {e:#}");
                    return;
                }
            }
        }
        let result = self.keys.as_mut().map(|device| device.emit(events));
        if let Some(Err(e)) = result {
            eprintln!("the pointer of the phone: {e}");
            self.keys = None;
        }
    }

    fn act(&mut self, guest: u64, deed: Deed) {
        match deed {
            Deed::Move { x, y } => {
                let events = self.rest.go(x, y);
                self.emit(&events);
            }
            Deed::Scroll { x, y } => {
                let events = self.rest.turn(x, y);
                self.emit(&events);
            }
            Deed::Button { b, d } => {
                let key = match b.as_str() {
                    "left" => KeyCode::BTN_LEFT,
                    "right" => KeyCode::BTN_RIGHT,
                    "middle" => KeyCode::BTN_MIDDLE,
                    _ => return,
                };
                let held = self.held.entry(guest).or_default();
                let was = held.contains(&key);
                if was == d {
                    return;
                }
                if d {
                    held.push(key);
                } else {
                    held.retain(|k| *k != key);
                }
                self.emit(&[press(key, d)]);
            }
            Deed::Tap { k } => {
                let Some(keys) = gamepad::keys(&k, &self.layout) else {
                    return;
                };
                let down: Vec<_> = keys.iter().map(|k| press(*k, true)).collect();
                let up: Vec<_> = keys.iter().rev().map(|k| press(*k, false)).collect();
                self.emit(&down);
                self.emit(&up);
            }
            Deed::Text { s } => type_text(&s),
            Deed::Pad(state) => self.play(guest, state),
            Deed::PadGone => {
                self.pads.remove(&guest);
            }
        }
    }

    fn play(&mut self, guest: u64, state: PadState) {
        if !self.pads.contains_key(&guest) {
            // Four players are enough for one deck.
            if self.pads.len() >= 4 {
                return;
            }
            match pad::controller(PAD_NAME) {
                Ok(device) => {
                    self.pads.insert(guest, (device, PadState::default()));
                }
                Err(e) => {
                    eprintln!("no controller for the phone: {e:#}");
                    return;
                }
            }
        }
        if let Some((device, old)) = self.pads.get_mut(&guest) {
            let events = change(old, &state);
            if !events.is_empty() {
                if let Err(e) = device.emit(&events) {
                    eprintln!("the controller of the phone: {e}");
                }
            }
            *old = state;
        }
    }
}

/// Waits until it is typed, so that the next key does not overtake it.
fn type_text(text: &str) {
    let text: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(LONGEST_TEXT)
        .collect();
    if text.is_empty() {
        return;
    }
    // Through its input, because everybody can see arguments. It may be a
    // password.
    // The program in front needs a moment for the new keys, or the first letter
    // is lost.
    let child = Command::new("wtype")
        .args(["-s", "50", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn();
    let result = child.and_then(|mut child| {
        if let Some(mut input) = child.stdin.take() {
            input.write_all(text.as_bytes())?;
        }
        child.wait()
    });
    if let Err(e) = result {
        eprintln!("wtype: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_the_page() {
        let read = |text: &str| serde_json::from_str::<Deed>(text).unwrap();
        assert_eq!(
            read(r#"{"t":"move","x":1.5,"y":-2}"#),
            Deed::Move { x: 1.5, y: -2.0 }
        );
        assert_eq!(
            read(r#"{"t":"button","b":"left","d":true}"#),
            Deed::Button {
                b: "left".into(),
                d: true
            }
        );
        assert_eq!(
            read(r#"{"t":"text","s":"Grüße 😀"}"#),
            Deed::Text {
                s: "Grüße 😀".into()
            }
        );
        assert_eq!(read(r#"{"t":"pad-gone"}"#), Deed::PadGone);
        let Deed::Pad(state) = read(r#"{"t":"pad","b":["south"],"l":[0.5,0]}"#) else {
            panic!("a controller");
        };
        assert_eq!(
            (state.b.len(), state.l, state.r),
            (1, (0.5, 0.0), (0.0, 0.0))
        );
        assert!(serde_json::from_str::<Deed>(r#"{"t":"run","c":"rm"}"#).is_err());
    }

    #[test]
    fn slow_fingers_add_up() {
        let mut rest = Remainder::default();
        let way: i32 = (0..10)
            .flat_map(|_| rest.go(0.3, 0.0))
            .map(|e| e.value())
            .sum();
        assert!((2..=3).contains(&way), "{way}");
        let notches: i32 = (0..10)
            .flat_map(|_| rest.turn(0.0, -0.3))
            .filter(|e| e.code() == R::REL_WHEEL.0)
            .map(|e| e.value())
            .sum();
        assert!((-3..=-2).contains(&notches), "{notches}");
        // Nonsense does not throw the pointer away.
        assert!(rest.go(f32::NAN, f32::INFINITY).is_empty());
        assert!(rest.go(1e30, 0.0)[0].value() <= 4000);
    }

    #[test]
    fn tells_only_what_has_changed() {
        let none = PadState::default();
        let some = PadState {
            b: vec!["south".into(), "left".into(), "nonsense".into()],
            l: (2.0, 0.0),
            ..PadState::default()
        };
        let events = change(&none, &some);
        let codes: Vec<_> = events.iter().map(|e| (e.code(), e.value())).collect();
        assert_eq!(
            codes,
            [
                (KeyCode::BTN_SOUTH.0, 1),
                (A::ABS_X.0, 32767),
                (A::ABS_HAT0X.0, -1)
            ]
        );
        assert!(change(&some, &some).is_empty());
        assert_eq!(change(&some, &none).len(), 3);
    }
}
