//! Real controllers with buttons that do something else. As long as nothing
//! is changed, programs see the controller as it is. With a mapping, it
//! belongs to Pi-Deck alone, and programs see one made by the kernel, a
//! keyboard and a mouse instead.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use evdev::uinput::VirtualDevice;
use evdev::{
    AbsoluteAxisCode, AttributeSet, Device, EventType, InputEvent, KeyCode, RelativeAxisCode,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::inotify;
use serde::{Deserialize, Serialize};

use crate::link::{News, tell};
use crate::pad;

/// The interface leaves a controller with this name alone.
pub const NAME: &str = "Pi-Deck controller";
const KEYS_NAME: &str = "Pi-Deck controller as keyboard and mouse";
/// Between two steps of the pointer.
const STEP: Duration = Duration::from_millis(8);
/// How far a trigger has to be pulled to count as a button, and how far it may
/// come back.
const PULLED: f32 = 0.4;
const LOOSE: f32 = 0.28;
/// How far a stick has to go to count as a key.
const KEY: f32 = 0.5;
/// Pixels in a second at full speed, and notches of a wheel.
const POINTER: f32 = 1100.0;
const WHEEL: f32 = 14.0;

/// By their place, because every maker writes something else on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    South,
    East,
    West,
    North,
    L1,
    R1,
    L2,
    R2,
    L3,
    R3,
    Select,
    Start,
    Guide,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stick {
    /// Stays what it is.
    #[default]
    Same,
    /// Does what the other one does.
    Other,
    Pointer,
    Wheel,
    Arrows,
    Wasd,
    Nothing,
}

/// What the buttons and sticks do. Buttons that are missing stay as they are.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Mapping {
    /// `none`, `pad-` and a button, `mouse-left`, `wheel-up` or keys such as
    /// `ctrl+c`.
    #[serde(default)]
    pub buttons: HashMap<Button, String>,
    #[serde(default)]
    pub left: Stick,
    #[serde(default)]
    pub right: Stick,
    /// Of the pointer, 1 is usual.
    #[serde(default = "one")]
    pub speed: f32,
    /// The part in the middle of a stick that does nothing.
    #[serde(default = "rest")]
    pub rest: f32,
    /// The first letters of the keyboard layout, some have letters in other
    /// places.
    #[serde(default)]
    pub layout: String,
}

fn one() -> f32 {
    1.0
}

fn rest() -> f32 {
    0.14
}

#[derive(Clone, Debug, PartialEq)]
enum Target {
    Nothing,
    Pad(Button),
    /// Keys and buttons of a mouse, all at once.
    Keys(Vec<KeyCode>),
    Wheel(f32, f32),
}

const BUTTONS: [(Button, KeyCode); 17] = [
    (Button::South, KeyCode::BTN_SOUTH),
    (Button::East, KeyCode::BTN_EAST),
    // The codes of these two are called after the letters of an Xbox
    // controller, see `Shape`.
    (Button::West, KeyCode::BTN_NORTH),
    (Button::North, KeyCode::BTN_WEST),
    (Button::L1, KeyCode::BTN_TL),
    (Button::R1, KeyCode::BTN_TR),
    (Button::L2, KeyCode::BTN_TL2),
    (Button::R2, KeyCode::BTN_TR2),
    (Button::L3, KeyCode::BTN_THUMBL),
    (Button::R3, KeyCode::BTN_THUMBR),
    (Button::Select, KeyCode::BTN_SELECT),
    (Button::Start, KeyCode::BTN_START),
    (Button::Guide, KeyCode::BTN_MODE),
    (Button::Up, KeyCode::BTN_DPAD_UP),
    (Button::Down, KeyCode::BTN_DPAD_DOWN),
    (Button::Left, KeyCode::BTN_DPAD_LEFT),
    (Button::Right, KeyCode::BTN_DPAD_RIGHT),
];

/// Names of keys the interface may use, besides single letters and digits.
const NAMED: [(&str, KeyCode); 38] = [
    ("enter", KeyCode::KEY_ENTER),
    ("escape", KeyCode::KEY_ESC),
    ("space", KeyCode::KEY_SPACE),
    ("tab", KeyCode::KEY_TAB),
    ("backspace", KeyCode::KEY_BACKSPACE),
    ("delete", KeyCode::KEY_DELETE),
    ("insert", KeyCode::KEY_INSERT),
    ("home", KeyCode::KEY_HOME),
    ("end", KeyCode::KEY_END),
    ("page-up", KeyCode::KEY_PAGEUP),
    ("page-down", KeyCode::KEY_PAGEDOWN),
    ("up", KeyCode::KEY_UP),
    ("down", KeyCode::KEY_DOWN),
    ("left", KeyCode::KEY_LEFT),
    ("right", KeyCode::KEY_RIGHT),
    ("shift", KeyCode::KEY_LEFTSHIFT),
    ("ctrl", KeyCode::KEY_LEFTCTRL),
    ("alt", KeyCode::KEY_LEFTALT),
    ("super", KeyCode::KEY_LEFTMETA),
    ("f1", KeyCode::KEY_F1),
    ("f2", KeyCode::KEY_F2),
    ("f3", KeyCode::KEY_F3),
    ("f4", KeyCode::KEY_F4),
    ("f5", KeyCode::KEY_F5),
    ("f6", KeyCode::KEY_F6),
    ("f7", KeyCode::KEY_F7),
    ("f8", KeyCode::KEY_F8),
    ("f9", KeyCode::KEY_F9),
    ("f10", KeyCode::KEY_F10),
    ("f11", KeyCode::KEY_F11),
    ("f12", KeyCode::KEY_F12),
    ("mouse-left", KeyCode::BTN_LEFT),
    ("mouse-right", KeyCode::BTN_RIGHT),
    ("mouse-middle", KeyCode::BTN_MIDDLE),
    ("volume-up", KeyCode::KEY_VOLUMEUP),
    ("volume-down", KeyCode::KEY_VOLUMEDOWN),
    ("play", KeyCode::KEY_PLAYPAUSE),
    ("next", KeyCode::KEY_NEXTSONG),
];

const LETTERS: [KeyCode; 26] = [
    KeyCode::KEY_A,
    KeyCode::KEY_B,
    KeyCode::KEY_C,
    KeyCode::KEY_D,
    KeyCode::KEY_E,
    KeyCode::KEY_F,
    KeyCode::KEY_G,
    KeyCode::KEY_H,
    KeyCode::KEY_I,
    KeyCode::KEY_J,
    KeyCode::KEY_K,
    KeyCode::KEY_L,
    KeyCode::KEY_M,
    KeyCode::KEY_N,
    KeyCode::KEY_O,
    KeyCode::KEY_P,
    KeyCode::KEY_Q,
    KeyCode::KEY_R,
    KeyCode::KEY_S,
    KeyCode::KEY_T,
    KeyCode::KEY_U,
    KeyCode::KEY_V,
    KeyCode::KEY_W,
    KeyCode::KEY_X,
    KeyCode::KEY_Y,
    KeyCode::KEY_Z,
];

const DIGITS: [KeyCode; 10] = [
    KeyCode::KEY_0,
    KeyCode::KEY_1,
    KeyCode::KEY_2,
    KeyCode::KEY_3,
    KeyCode::KEY_4,
    KeyCode::KEY_5,
    KeyCode::KEY_6,
    KeyCode::KEY_7,
    KeyCode::KEY_8,
    KeyCode::KEY_9,
];

/// The key with this letter on it. The kernel only knows places, and names
/// them after an American keyboard.
fn key(name: &str, layout: &str) -> Option<KeyCode> {
    if let Some((_, code)) = NAMED.iter().find(|(n, _)| *n == name) {
        return Some(*code);
    }
    let mut letters = name.chars();
    let (letter, None) = (letters.next()?, letters.next()) else {
        return None;
    };
    let place = match (layout.get(..2).unwrap_or(layout), letter) {
        ("de" | "at" | "ch" | "cz" | "hu", 'y') => 'z',
        ("de" | "at" | "ch" | "cz" | "hu", 'z') => 'y',
        ("fr" | "be", 'a') => 'q',
        ("fr" | "be", 'q') => 'a',
        ("fr" | "be", 'z') => 'w',
        ("fr" | "be", 'w') => 'z',
        ("fr" | "be", 'm') => return Some(KeyCode::KEY_SEMICOLON),
        (_, other) => other,
    };
    match place {
        'a'..='z' => LETTERS.get(place as usize - 'a' as usize).copied(),
        '0'..='9' => DIGITS.get(place as usize - '0' as usize).copied(),
        _ => None,
    }
}

/// Such as `ctrl+shift+c`, in the order they are pressed.
pub fn keys(text: &str, layout: &str) -> Option<Vec<KeyCode>> {
    let keys: Option<Vec<KeyCode>> = text.split('+').map(|name| key(name, layout)).collect();
    keys.filter(|k| (1..=4).contains(&k.len()))
}

impl Target {
    fn parse(text: &str, layout: &str) -> Option<Self> {
        match text {
            "none" => return Some(Self::Nothing),
            "wheel-up" => return Some(Self::Wheel(0.0, 0.6)),
            "wheel-down" => return Some(Self::Wheel(0.0, -0.6)),
            _ => {}
        }
        if let Some(name) = text.strip_prefix("pad-") {
            let button = serde_json::from_value(serde_json::Value::String(name.into())).ok()?;
            return Some(Self::Pad(button));
        }
        keys(text, layout).map(Self::Keys)
    }
}

/// How a controller numbers its buttons and axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    /// The code called north is really the upper one.
    true_names: bool,
    right: (AbsoluteAxisCode, AbsoluteAxisCode),
    triggers: Option<(AbsoluteAxisCode, AbsoluteAxisCode)>,
}

impl Shape {
    fn of(vendor: u16, has: impl Fn(AbsoluteAxisCode) -> bool) -> Self {
        use AbsoluteAxisCode as A;
        const SONY: u16 = 0x054c;
        const NINTENDO: u16 = 0x057e;
        let (right, triggers) = if has(A::ABS_GAS) && has(A::ABS_BRAKE) {
            // An Xbox controller over Bluetooth.
            let right = if has(A::ABS_RX) {
                (A::ABS_RX, A::ABS_RY)
            } else {
                (A::ABS_Z, A::ABS_RZ)
            };
            (right, Some((A::ABS_BRAKE, A::ABS_GAS)))
        } else if has(A::ABS_RX) {
            (
                (A::ABS_RX, A::ABS_RY),
                has(A::ABS_Z).then_some((A::ABS_Z, A::ABS_RZ)),
            )
        } else {
            ((A::ABS_Z, A::ABS_RZ), None)
        };
        Self {
            true_names: matches!(vendor, SONY | NINTENDO),
            right,
            triggers,
        }
    }

    fn button(self, code: KeyCode) -> Option<Button> {
        let known = BUTTONS.iter().find(|(_, c)| *c == code)?.0;
        Some(match (self.true_names, known) {
            (true, Button::West) => Button::North,
            (true, Button::North) => Button::West,
            (_, other) => other,
        })
    }
}

/// Everything the user does with a controller right now.
#[derive(Clone, Debug, Default, PartialEq)]
struct Hands {
    buttons: HashSet<Button>,
    left: (f32, f32),
    right: (f32, f32),
    pull: (f32, f32),
}

impl Hands {
    fn hold(&mut self, button: Button, down: bool) {
        if down {
            self.buttons.insert(button);
        } else {
            self.buttons.remove(&button);
        }
    }

    /// `value` goes from -1 to 1, or from 0 for triggers.
    fn move_axis(&mut self, shape: Shape, axis: AbsoluteAxisCode, value: f32) {
        use AbsoluteAxisCode as A;
        match axis {
            A::ABS_X => self.left.0 = value,
            A::ABS_Y => self.left.1 = value,
            A::ABS_HAT0X => {
                self.hold(Button::Left, value < -0.5);
                self.hold(Button::Right, value > 0.5);
            }
            A::ABS_HAT0Y => {
                self.hold(Button::Up, value < -0.5);
                self.hold(Button::Down, value > 0.5);
            }
            _ if axis == shape.right.0 => self.right.0 = value,
            _ if axis == shape.right.1 => self.right.1 = value,
            _ => {
                let Some((l, r)) = shape.triggers else { return };
                let pull = value.clamp(0.0, 1.0);
                let button = if axis == l {
                    self.pull.0 = pull;
                    Button::L2
                } else if axis == r {
                    self.pull.1 = pull;
                    Button::R2
                } else {
                    return;
                };
                let held = self.buttons.contains(&button);
                self.hold(button, pull > if held { LOOSE } else { PULLED });
            }
        }
    }
}

/// What programs should see.
#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    keys: HashSet<KeyCode>,
    pad: Hands,
    /// Directions, -1 to 1.
    pointer: (f32, f32),
    wheel: (f32, f32),
}

impl Mapping {
    fn sane(self) -> Self {
        // The session says which layout the system has.
        let layout = if self.layout.is_empty() {
            std::env::var("XKB_DEFAULT_LAYOUT").unwrap_or_default()
        } else {
            self.layout
        };
        let number = |n: f32, least: f32, most: f32, usual: f32| {
            if n.is_finite() {
                n.clamp(least, most)
            } else {
                usual
            }
        };
        Self {
            speed: number(self.speed, 0.2, 4.0, 1.0),
            rest: number(self.rest, 0.02, 0.6, rest()),
            layout,
            ..self
        }
    }

    fn targets(&self) -> HashMap<Button, Target> {
        self.buttons
            .iter()
            .filter_map(|(button, text)| Some((*button, Target::parse(text, &self.layout)?)))
            .collect()
    }

    /// Something of the controller is left for programs.
    fn needs_pad(&self) -> bool {
        let stick = |s: Stick| matches!(s, Stick::Same | Stick::Other);
        let targets = self.targets();
        stick(self.left)
            || stick(self.right)
            || BUTTONS.iter().any(|(button, _)| {
                // The one in the middle always leads to Pi-Deck.
                *button != Button::Guide
                    && targets
                        .get(button)
                        .is_none_or(|t| matches!(t, Target::Pad(_)))
            })
    }

    fn apply(&self, targets: &HashMap<Button, Target>, hands: &Hands) -> Wanted {
        let mut wanted = Wanted::default();
        for button in &hands.buttons {
            match targets.get(button) {
                Some(Target::Nothing) => {}
                Some(Target::Keys(keys)) => wanted.keys.extend(keys),
                Some(Target::Wheel(x, y)) => {
                    wanted.wheel.0 += x;
                    wanted.wheel.1 += y;
                }
                Some(Target::Pad(other)) => wanted.pad.hold(*other, true),
                None => wanted.pad.hold(*button, true),
            }
        }
        // Triggers that stay triggers keep how far they are pulled.
        for (button, pull) in [(Button::L2, hands.pull.0), (Button::R2, hands.pull.1)] {
            let goes_to = match targets.get(&button) {
                None => button,
                Some(Target::Pad(other)) => *other,
                Some(_) => continue,
            };
            match goes_to {
                Button::L2 => wanted.pad.pull.0 = wanted.pad.pull.0.max(pull),
                Button::R2 => wanted.pad.pull.1 = wanted.pad.pull.1.max(pull),
                _ => {}
            }
        }
        for (button, at) in [(Button::L2, 0), (Button::R2, 1)] {
            let pull = if at == 0 {
                &mut wanted.pad.pull.0
            } else {
                &mut wanted.pad.pull.1
            };
            if wanted.pad.buttons.contains(&button) && *pull < PULLED {
                *pull = 1.0;
            }
        }
        for (stick, place, right) in [
            (self.left, hands.left, false),
            (self.right, hands.right, true),
        ] {
            let quiet = calm(place, self.rest);
            let keys = |wanted: &mut Wanted, names: [KeyCode; 4]| {
                for (on, code) in [
                    (quiet.1 < -KEY, names[0]),
                    (quiet.0 < -KEY, names[1]),
                    (quiet.1 > KEY, names[2]),
                    (quiet.0 > KEY, names[3]),
                ] {
                    if on {
                        wanted.keys.insert(code);
                    }
                }
            };
            match stick {
                Stick::Same if right => wanted.pad.right = place,
                Stick::Same => wanted.pad.left = place,
                Stick::Other if right => wanted.pad.left = place,
                Stick::Other => wanted.pad.right = place,
                Stick::Pointer => {
                    wanted.pointer.0 += quiet.0;
                    wanted.pointer.1 += quiet.1;
                }
                Stick::Wheel => {
                    wanted.wheel.0 += quiet.0;
                    wanted.wheel.1 -= quiet.1;
                }
                Stick::Arrows => keys(
                    &mut wanted,
                    [
                        KeyCode::KEY_UP,
                        KeyCode::KEY_LEFT,
                        KeyCode::KEY_DOWN,
                        KeyCode::KEY_RIGHT,
                    ],
                ),
                Stick::Wasd => keys(
                    &mut wanted,
                    // Games ask for the places, whatever is written there.
                    [
                        KeyCode::KEY_W,
                        KeyCode::KEY_A,
                        KeyCode::KEY_S,
                        KeyCode::KEY_D,
                    ],
                ),
                Stick::Nothing => {}
            }
        }
        wanted
    }
}

/// Nothing in the middle and all the way at the edge.
fn calm(at: (f32, f32), rest: f32) -> (f32, f32) {
    let far = at.0.hypot(at.1);
    if far <= rest {
        return (0.0, 0.0);
    }
    let k = ((far - rest) / (1.0 - rest)).min(1.0) / far;
    (at.0 * k, at.1 * k)
}

/// Slow near the middle, so that small things can be hit.
fn curve(at: (f32, f32)) -> (f32, f32) {
    let far = at.0.hypot(at.1).min(1.5);
    let k = far.powf(0.9);
    (at.0 * k, at.1 * k)
}

/// Turns what is wanted into events, only for what is different.
#[derive(Default)]
struct Voice {
    said: Wanted,
    /// Parts of a pixel and of a notch that are left.
    pointer: (f32, f32),
    wheel: (f32, f32),
    /// Fine steps since the last whole notch.
    fine: (i32, i32),
}

impl Voice {
    /// Events for the controller and for keyboard and mouse.
    fn say(&mut self, wanted: Wanted) -> (Vec<InputEvent>, Vec<InputEvent>) {
        let mut pad = Vec::new();
        let mut keys = Vec::new();
        let press =
            |code: KeyCode, down: bool| InputEvent::new(EventType::KEY.0, code.0, i32::from(down));
        // Released before others are pressed, `ctrl+c` after `ctrl+v` has to
        // stay two things.
        for code in self.said.keys.difference(&wanted.keys) {
            keys.push(press(*code, false));
        }
        let mut fresh: Vec<KeyCode> = wanted.keys.difference(&self.said.keys).copied().collect();
        // Shift and the like first.
        fresh.sort_by_key(|k| {
            let first = [
                KeyCode::KEY_LEFTSHIFT,
                KeyCode::KEY_LEFTCTRL,
                KeyCode::KEY_LEFTALT,
                KeyCode::KEY_LEFTMETA,
            ];
            (!first.contains(k), k.0)
        });
        keys.extend(fresh.into_iter().map(|k| press(k, true)));

        let (old, new) = (&self.said.pad, &wanted.pad);
        let mut axis = |code: AbsoluteAxisCode, before: i32, now: i32| {
            if before != now {
                pad.push(InputEvent::new(EventType::ABSOLUTE.0, code.0, now));
            }
        };
        let long = |v: f32| (v * 32767.0).round() as i32;
        let short = |v: f32| (v * 255.0).round() as i32;
        use AbsoluteAxisCode as A;
        axis(A::ABS_X, long(old.left.0), long(new.left.0));
        axis(A::ABS_Y, long(old.left.1), long(new.left.1));
        axis(A::ABS_RX, long(old.right.0), long(new.right.0));
        axis(A::ABS_RY, long(old.right.1), long(new.right.1));
        axis(A::ABS_Z, short(old.pull.0), short(new.pull.0));
        axis(A::ABS_RZ, short(old.pull.1), short(new.pull.1));
        let way = |hands: &Hands, less: Button, more: Button| {
            i32::from(hands.buttons.contains(&more)) - i32::from(hands.buttons.contains(&less))
        };
        for (code, less, more) in [
            (A::ABS_HAT0X, Button::Left, Button::Right),
            (A::ABS_HAT0Y, Button::Up, Button::Down),
        ] {
            axis(code, way(old, less, more), way(new, less, more));
        }
        for (button, code) in BUTTONS {
            // These are axes on the controller others see.
            let elsewhere = [
                Button::L2,
                Button::R2,
                Button::Up,
                Button::Down,
                Button::Left,
                Button::Right,
            ];
            let (was, is) = (old.buttons.contains(&button), new.buttons.contains(&button));
            if was != is && !elsewhere.contains(&button) {
                pad.push(press(code, is));
            }
        }
        self.said = wanted;
        (pad, keys)
    }

    fn moves(&self) -> bool {
        self.said.pointer != (0.0, 0.0) || self.said.wheel != (0.0, 0.0)
    }

    /// The pointer and the wheel go on as long as a stick is held.
    fn step(&mut self, seconds: f32, speed: f32) -> Vec<InputEvent> {
        let mut events = Vec::new();
        let mut roll = |code: RelativeAxisCode, value: i32| {
            if value != 0 {
                events.push(InputEvent::new(EventType::RELATIVE.0, code.0, value));
            }
        };
        fn whole(left: &mut f32, more: f32) -> i32 {
            *left += more;
            let whole = left.trunc();
            *left -= whole;
            whole as i32
        }
        let way = curve(self.said.pointer);
        let far = POINTER * speed * seconds;
        roll(
            RelativeAxisCode::REL_X,
            whole(&mut self.pointer.0, way.0 * far),
        );
        roll(
            RelativeAxisCode::REL_Y,
            whole(&mut self.pointer.1, way.1 * far),
        );
        // A notch has 120 fine steps.
        let turn = curve(self.said.wheel);
        let far = WHEEL * 120.0 * seconds;
        let x = whole(&mut self.wheel.0, turn.0 * far);
        let y = whole(&mut self.wheel.1, turn.1 * far);
        roll(RelativeAxisCode::REL_HWHEEL_HI_RES, x);
        roll(RelativeAxisCode::REL_WHEEL_HI_RES, y);
        self.fine.0 += x;
        self.fine.1 += y;
        roll(RelativeAxisCode::REL_HWHEEL, self.fine.0 / 120);
        roll(RelativeAxisCode::REL_WHEEL, self.fine.1 / 120);
        self.fine.0 %= 120;
        self.fine.1 %= 120;
        events
    }
}

/// A device with every key that has a name here, and a pointer.
pub fn keyboard_and_mouse(name: &str) -> Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for code in NAMED
        .iter()
        .map(|(_, code)| *code)
        .chain(LETTERS)
        .chain(DIGITS)
        .chain([KeyCode::KEY_SEMICOLON])
    {
        keys.insert(code);
    }
    let mut axes = AttributeSet::<RelativeAxisCode>::new();
    for code in [
        RelativeAxisCode::REL_X,
        RelativeAxisCode::REL_Y,
        RelativeAxisCode::REL_WHEEL,
        RelativeAxisCode::REL_HWHEEL,
        RelativeAxisCode::REL_WHEEL_HI_RES,
        RelativeAxisCode::REL_HWHEEL_HI_RES,
    ] {
        axes.insert(code);
    }
    Ok(VirtualDevice::builder()
        .context("this user may not make a keyboard")?
        .name(name)
        .with_keys(&keys)?
        .with_relative_axes(&axes)?
        .build()?)
}

struct Controller {
    device: Device,
    shape: Shape,
    ranges: HashMap<u16, (i32, i32)>,
    hands: Hands,
}

impl Controller {
    fn open(path: &Path) -> Option<Self> {
        let device = Device::open(path).ok()?;
        let keys = device.supported_keys()?;
        // The motion sensors and the touch pad of some come as devices of
        // their own.
        let real = keys.contains(KeyCode::BTN_SOUTH) && keys.contains(KeyCode::BTN_EAST);
        if !real || matches!(device.name(), Some(NAME | pad::NAME)) {
            return None;
        }
        device.set_nonblocking(true).ok()?;
        let mut ranges = HashMap::new();
        for (axis, info) in device.get_absinfo().ok()? {
            ranges.insert(axis.0, (info.minimum(), info.maximum()));
        }
        let vendor = device.input_id().vendor();
        let shape = Shape::of(vendor, |axis| ranges.contains_key(&axis.0));
        Some(Self {
            device,
            shape,
            ranges,
            hands: Hands::default(),
        })
    }

    fn take(&mut self, event: InputEvent) {
        if event.event_type() == EventType::KEY {
            if let Some(button) = self.shape.button(KeyCode(event.code())) {
                // Triggers that are axes too would say it twice.
                let twice =
                    matches!(button, Button::L2 | Button::R2) && self.shape.triggers.is_some();
                if !twice && event.value() != 2 {
                    self.hands.hold(button, event.value() != 0);
                }
            }
        } else if event.event_type() == EventType::ABSOLUTE {
            let axis = AbsoluteAxisCode(event.code());
            let Some((least, most)) = self.ranges.get(&axis.0).copied() else {
                return;
            };
            let share = (event.value() - least) as f32 / (most - least).max(1) as f32;
            let trigger = self
                .shape
                .triggers
                .is_some_and(|(l, r)| axis == l || axis == r);
            let value = if trigger { share } else { share * 2.0 - 1.0 };
            self.hands.move_axis(self.shape, axis, value);
        }
    }
}

/// Lives in a thread of its own, so that the pointer moves evenly.
pub struct Mapper {
    orders: Sender<Option<Mapping>>,
    bell: OwnedFd,
}

impl Mapper {
    pub fn start() -> Result<Self> {
        let (orders, waiting) = channel();
        let (heard, bell) = rustix::pipe::pipe_with(
            rustix::pipe::PipeFlags::CLOEXEC | rustix::pipe::PipeFlags::NONBLOCK,
        )?;
        std::thread::Builder::new()
            .name("controllers".into())
            .spawn(move || {
                if let Err(e) = work(&waiting, &heard) {
                    eprintln!("controllers stay as they are: {e:#}");
                }
            })?;
        Ok(Self { orders, bell })
    }

    pub fn set(&self, mapping: Option<Mapping>) {
        if self.orders.send(mapping).is_ok() {
            let _ = rustix::io::write(&self.bell, b"!");
        }
    }
}

#[derive(Default)]
struct Work {
    mapping: Option<(Mapping, HashMap<Button, Target>)>,
    controllers: HashMap<PathBuf, Controller>,
    voice: Voice,
    pad: Option<VirtualDevice>,
    keys: Option<VirtualDevice>,
    guide: bool,
}

impl Work {
    fn change(&mut self, mapping: Option<Mapping>) {
        // Nothing stays pressed.
        self.speak(Wanted::default());
        let mapping = mapping.map(Mapping::sane);
        if mapping.as_ref().is_none_or(|m| !m.needs_pad()) {
            self.pad = None;
        }
        self.mapping = mapping.map(|m| {
            let targets = m.targets();
            (m, targets)
        });
        if self.mapping.is_none() {
            // Closing them gives them back.
            self.controllers.clear();
            return;
        }
        self.look();
        self.act();
    }

    /// Takes the controllers that are there.
    fn look(&mut self) {
        let Some((mapping, _)) = &self.mapping else {
            return;
        };
        let needs_pad = mapping.needs_pad();
        self.controllers.retain(|path, _| path.exists());
        let Ok(entries) = std::fs::read_dir("/dev/input") else {
            return;
        };
        for path in entries.flatten().map(|e| e.path()) {
            let event = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("event"));
            if !event || self.controllers.contains_key(&path) {
                continue;
            }
            let Some(mut controller) = Controller::open(&path) else {
                continue;
            };
            // Only taken away from others if there is something instead.
            if self.keys.is_none() {
                match keyboard_and_mouse(KEYS_NAME) {
                    Ok(device) => self.keys = Some(device),
                    Err(e) => {
                        eprintln!("no mapping: {e:#}");
                        return;
                    }
                }
            }
            if needs_pad && self.pad.is_none() {
                match pad::controller(NAME) {
                    Ok(device) => self.pad = Some(device),
                    Err(e) => {
                        eprintln!("no mapping: {e:#}");
                        return;
                    }
                }
            }
            if let Err(e) = controller.device.grab() {
                eprintln!("somebody else holds the controller: {e}");
                continue;
            }
            self.controllers.insert(path, controller);
        }
    }

    fn speak(&mut self, wanted: Wanted) {
        let (pad, keys) = self.voice.say(wanted);
        if let Some(device) = self.pad.as_mut().filter(|_| !pad.is_empty()) {
            if let Err(e) = device.emit(&pad) {
                eprintln!("the controller does not work: {e}");
            }
        }
        self.type_in(&keys);
    }

    fn type_in(&mut self, events: &[InputEvent]) {
        if let Some(device) = self.keys.as_mut().filter(|_| !events.is_empty()) {
            if let Err(e) = device.emit(events) {
                eprintln!("the keys of the controller do not work: {e}");
            }
        }
    }

    /// Everybody plays the same controller, as with two hands more.
    fn act(&mut self) {
        let Some((mapping, targets)) = &self.mapping else {
            return;
        };
        let mut hands = Hands::default();
        let further = |a: (f32, f32), b: (f32, f32)| {
            if b.0.hypot(b.1) > a.0.hypot(a.1) {
                b
            } else {
                a
            }
        };
        for one in self.controllers.values() {
            hands.buttons.extend(&one.hands.buttons);
            hands.left = further(hands.left, one.hands.left);
            hands.right = further(hands.right, one.hands.right);
            hands.pull.0 = hands.pull.0.max(one.hands.pull.0);
            hands.pull.1 = hands.pull.1.max(one.hands.pull.1);
        }
        // Leads to Pi-Deck from everywhere, whatever else is changed.
        let guide = hands.buttons.remove(&Button::Guide);
        if guide && !self.guide {
            tell(&News::Guide);
        }
        self.guide = guide;
        let wanted = mapping.apply(targets, &hands);
        self.speak(wanted);
    }

    fn listen(&mut self) {
        let mut gone = Vec::new();
        for (path, controller) in &mut self.controllers {
            loop {
                let events: Vec<InputEvent> = match controller.device.fetch_events() {
                    Ok(events) => events.collect(),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => {
                        // Switched off.
                        gone.push(path.clone());
                        break;
                    }
                };
                for event in events {
                    controller.take(event);
                }
            }
        }
        for path in gone {
            self.controllers.remove(&path);
        }
        self.act();
    }
}

fn work(orders: &Receiver<Option<Mapping>>, bell: &OwnedFd) -> Result<()> {
    let watch = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)?;
    inotify::add_watch(
        &watch,
        "/dev/input",
        inotify::WatchFlags::CREATE | inotify::WatchFlags::ATTRIB,
    )?;
    let mut state = Work::default();
    let mut last = Instant::now();
    // The rights come a moment after the file.
    let mut look_again: Option<Instant> = None;
    loop {
        let moving = state.voice.moves();
        let wait = if moving {
            Some(STEP.saturating_sub(last.elapsed()))
        } else {
            look_again.map(|then| then.saturating_duration_since(Instant::now()))
        };
        let (rung, plugged, played) = {
            let mut waiting = vec![
                PollFd::new(bell, PollFlags::IN),
                PollFd::new(&watch, PollFlags::IN),
            ];
            for one in state.controllers.values() {
                // Safe: the device outlives this block.
                let fd = unsafe { BorrowedFd::borrow_raw(one.device.as_raw_fd()) };
                waiting.push(PollFd::from_borrowed_fd(fd, PollFlags::IN));
            }
            let time = wait.map(|rest| Timespec {
                tv_sec: rest.as_secs() as i64,
                tv_nsec: rest.subsec_nanos().into(),
            });
            match poll(&mut waiting, time.as_ref()) {
                Err(rustix::io::Errno::INTR) => continue,
                other => other?,
            };
            let ready = |w: &PollFd| !w.revents().is_empty();
            (
                ready(&waiting[0]),
                ready(&waiting[1]),
                waiting[2..].iter().any(ready),
            )
        };
        if rung {
            let mut block = [0u8; 64];
            if rustix::io::read(bell.as_fd(), &mut block).is_ok_and(|n| n == 0) {
                return Ok(());
            }
            // Only the last one counts.
            if let Some(mapping) = orders.try_iter().last() {
                state.change(mapping);
            }
        }
        if plugged {
            let mut block = [0u8; 4096];
            while rustix::io::read(&watch, &mut block).is_ok_and(|n| n > 0) {}
            look_again = Some(Instant::now() + Duration::from_millis(700));
        }
        if look_again.is_some_and(|then| then <= Instant::now()) {
            look_again = None;
            state.look();
        }
        if played {
            state.listen();
        }
        let now = Instant::now();
        if state.voice.moves() {
            if !moving {
                last = now;
            } else if now - last >= STEP {
                // After a pause, one step and no jump.
                let seconds = (now - last).as_secs_f32().min(0.05);
                last = now;
                let speed = state.mapping.as_ref().map_or(1.0, |(m, _)| m.speed);
                let events = state.voice.step(seconds, speed);
                state.type_in(&events);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping(text: &str) -> (Mapping, HashMap<Button, Target>) {
        let one = serde_json::from_str::<Mapping>(text).unwrap().sane();
        let targets = one.targets();
        (one, targets)
    }

    const MOUSE: &str = r#"{"left":"pointer","right":"wheel","layout":"de","buttons":{
        "south":"mouse-left","east":"escape","west":"mouse-right","north":"enter","l1":"alt+left","r1":"y",
        "l2":"wheel-up","r2":"wheel-down","select":"tab","start":"super","l3":"none","r3":"none",
        "up":"up","down":"down","left":"left","right":"right"}}"#;

    #[test]
    fn letters_are_where_the_layout_has_them() {
        assert_eq!(key("y", "de"), Some(KeyCode::KEY_Z));
        assert_eq!(key("y", "us"), Some(KeyCode::KEY_Y));
        assert_eq!(key("a", "fr"), Some(KeyCode::KEY_Q));
        assert_eq!(key("7", "de"), Some(KeyCode::KEY_7));
        assert_eq!(key("f12", ""), Some(KeyCode::KEY_F12));
        for wrong in ["", "ä", "enter ", "rm"] {
            assert_eq!(key(wrong, "de"), None, "{wrong}");
        }
        assert_eq!(
            Target::parse("ctrl+shift+c", "de"),
            Some(Target::Keys(vec![
                KeyCode::KEY_LEFTCTRL,
                KeyCode::KEY_LEFTSHIFT,
                KeyCode::KEY_C
            ]))
        );
        assert_eq!(
            Target::parse("pad-east", ""),
            Some(Target::Pad(Button::East))
        );
        assert_eq!(Target::parse("pad-nonsense", ""), None);
        assert_eq!(Target::parse("a+b+c+d+e", ""), None);
    }

    #[test]
    fn knows_the_controllers_of_all_makers() {
        use AbsoluteAxisCode as A;
        let cable = Shape::of(0x045e, |a| a != A::ABS_GAS && a != A::ABS_BRAKE);
        assert_eq!(cable.right, (A::ABS_RX, A::ABS_RY));
        assert_eq!(cable.triggers, Some((A::ABS_Z, A::ABS_RZ)));
        // The button with the X, at the left.
        assert_eq!(cable.button(KeyCode::BTN_NORTH), Some(Button::West));
        let air = Shape::of(0x045e, |a| a != A::ABS_RX && a != A::ABS_RY);
        assert_eq!(air.right, (A::ABS_Z, A::ABS_RZ));
        assert_eq!(air.triggers, Some((A::ABS_BRAKE, A::ABS_GAS)));
        let sony = Shape::of(0x054c, |a| a != A::ABS_GAS);
        // The triangle, at the top.
        assert_eq!(sony.button(KeyCode::BTN_NORTH), Some(Button::North));
        let plain = Shape::of(0x0079, |a| {
            [A::ABS_X, A::ABS_Y, A::ABS_Z, A::ABS_RZ].contains(&a)
        });
        assert_eq!(plain.triggers, None);
        assert_eq!(plain.button(KeyCode::BTN_TL2), Some(Button::L2));
        assert_eq!(plain.button(KeyCode::KEY_A), None);
    }

    #[test]
    fn becomes_a_mouse_and_a_keyboard() {
        let (mouse, targets) = mapping(MOUSE);
        assert!(!mouse.needs_pad());
        let mut hands = Hands::default();
        hands.hold(Button::South, true);
        hands.hold(Button::R1, true);
        hands.left = (1.0, 0.0);
        let wanted = mouse.apply(&targets, &hands);
        assert_eq!(
            wanted.keys,
            HashSet::from([KeyCode::BTN_LEFT, KeyCode::KEY_Z])
        );
        assert_eq!(wanted.pointer, (1.0, 0.0));
        assert_eq!(wanted.pad, Hands::default());

        let mut voice = Voice::default();
        let (pad, keys) = voice.say(wanted.clone());
        assert!(pad.is_empty());
        assert_eq!(keys.len(), 2);
        assert!(keys.iter().all(|e| e.value() == 1));
        // The same once more says nothing new, but the pointer goes on.
        assert!(voice.say(wanted).1.is_empty());
        assert!(voice.moves());
        let far: i32 = (0..125)
            .flat_map(|_| voice.step(0.008, 1.0))
            .map(|e| e.value())
            .sum();
        assert!((1090..=1100).contains(&far), "{far}");
        let (_, keys) = voice.say(Wanted::default());
        assert!(keys.len() == 2 && keys.iter().all(|e| e.value() == 0));
        assert!(!voice.moves() && voice.step(0.008, 1.0).is_empty());
    }

    #[test]
    fn a_wheel_turns_in_fine_steps_and_whole_notches() {
        let (mouse, targets) = mapping(MOUSE);
        let hands = Hands {
            right: (0.0, 1.0),
            ..Hands::default()
        };
        let mut voice = Voice::default();
        voice.say(mouse.apply(&targets, &hands));
        let events: Vec<InputEvent> = (0..125).flat_map(|_| voice.step(0.008, 1.0)).collect();
        let sum = |code: RelativeAxisCode| -> i32 {
            events
                .iter()
                .filter(|e| e.code() == code.0)
                .map(|e| e.value())
                .sum()
        };
        // Down is negative.
        assert!((-14..=-13).contains(&sum(RelativeAxisCode::REL_WHEEL)));
        assert!((-1680..=-1670).contains(&sum(RelativeAxisCode::REL_WHEEL_HI_RES)));
        assert_eq!(sum(RelativeAxisCode::REL_X), 0);
    }

    #[test]
    fn swaps_buttons_and_keeps_the_rest() {
        let (swap, targets) = mapping(
            r#"{"buttons":{"south":"pad-east","east":"pad-south","l2":"pad-l1","l1":"pad-l2"}}"#,
        );
        assert!(swap.needs_pad());
        let mut hands = Hands::default();
        hands.hold(Button::South, true);
        hands.hold(Button::Up, true);
        hands.hold(Button::L1, true);
        hands.left = (0.5, -1.0);
        hands.pull = (0.0, 0.6);
        let wanted = swap.apply(&targets, &hands);
        let events = Voice::default().say(wanted).0;
        let value = |kind: EventType, code: u16| {
            events
                .iter()
                .find(|e| e.event_type() == kind && e.code() == code)
                .map(|e| e.value())
        };
        use AbsoluteAxisCode as A;
        assert_eq!(value(EventType::KEY, KeyCode::BTN_EAST.0), Some(1));
        assert_eq!(value(EventType::KEY, KeyCode::BTN_SOUTH.0), None);
        assert_eq!(value(EventType::ABSOLUTE, A::ABS_HAT0Y.0), Some(-1));
        assert_eq!(value(EventType::ABSOLUTE, A::ABS_X.0), Some(16384));
        assert_eq!(value(EventType::ABSOLUTE, A::ABS_Y.0), Some(-32767));
        // A button that became a trigger is pulled all the way.
        assert_eq!(value(EventType::ABSOLUTE, A::ABS_Z.0), Some(255));
        assert_eq!(value(EventType::ABSOLUTE, A::ABS_RZ.0), Some(153));
    }

    #[test]
    fn triggers_and_sticks_do_not_flutter() {
        let shape = Shape::of(0x045e, |a| a != AbsoluteAxisCode::ABS_GAS);
        let mut hands = Hands::default();
        let mut pull = |value: f32| {
            hands.move_axis(shape, AbsoluteAxisCode::ABS_RZ, value);
            hands.buttons.contains(&Button::R2)
        };
        assert!(!pull(0.35) && pull(0.45) && pull(0.35) && !pull(0.2));
        assert_eq!(calm((0.1, 0.05), 0.14), (0.0, 0.0));
        let edge = calm((0.0, -1.0), 0.14);
        assert!((edge.1 + 1.0).abs() < 0.001);
        let (keys, targets) = mapping(r#"{"left":"wasd","right":"arrows"}"#);
        let held = Hands {
            left: (0.8, -0.8),
            right: (-1.0, 0.1),
            ..Hands::default()
        };
        assert_eq!(
            keys.apply(&targets, &held).keys,
            HashSet::from([KeyCode::KEY_W, KeyCode::KEY_D, KeyCode::KEY_LEFT])
        );
    }

    #[test]
    fn strange_numbers_do_no_harm() {
        let one = Mapping {
            speed: f32::NAN,
            rest: 9.0,
            ..Mapping::default()
        }
        .sane();
        assert_eq!((one.speed, one.rest), (1.0, 0.6));
        let (_, targets) = mapping(r#"{"buttons":{"south":"rm -rf"}}"#);
        assert!(targets.is_empty(), "stays what it is");
    }
}
