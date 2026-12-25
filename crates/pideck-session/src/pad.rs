//! Buttons on the screen for games. They look like a controller to every
//! program, because the kernel provides one (`uinput`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventType, InputEvent, InputId, KeyCode,
    UinputAbsSetup,
};
use serde::Deserialize;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::paint::{Canvas, Face, Tone};
use crate::screen::{Place, Role, State};

/// The interface leaves a controller with this name alone.
pub const NAME: &str = "Pi-Deck touch buttons";
/// Half of the time between two shots of a button that repeats.
const REPEAT: Duration = Duration::from_millis(42);
/// The middle of a stick where nothing happens, as a share of its way.
const REST: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Cross,
    Stick,
    RightStick,
    /// The four buttons at the right.
    Buttons,
    /// Only the two a Game Boy has.
    Pair,
    L,
    R,
    L2,
    R2,
    Select,
    Start,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Part {
    pub kind: Kind,
    /// The middle, on a screen of 1024 × 600.
    pub x: f32,
    pub y: f32,
    #[serde(default = "one")]
    pub size: f32,
    /// Fires again and again while it is held.
    #[serde(default)]
    pub repeat: bool,
}

fn one() -> f32 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Layout {
    pub parts: Vec<Part>,
    #[serde(default = "one")]
    pub opacity: f32,
    /// Shapes instead of letters.
    #[serde(default)]
    pub shapes: bool,
}

impl Kind {
    /// Width and height at the usual size.
    fn extent(self) -> (f32, f32) {
        match self {
            Self::Cross => (176.0, 176.0),
            Self::Stick | Self::RightStick => (164.0, 164.0),
            Self::Buttons => (196.0, 196.0),
            Self::Pair => (190.0, 150.0),
            Self::L | Self::R | Self::L2 | Self::R2 => (118.0, 58.0),
            Self::Select | Self::Start => (98.0, 46.0),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::L2 => "L2",
            Self::R2 => "R2",
            Self::Select => "Select",
            Self::Start => "Start",
            _ => "",
        }
    }

    /// Middle and key of the round buttons, as shares of the extent.
    fn spots(self) -> &'static [(f32, f32, KeyCode)] {
        // On this kind of controller the kernel calls the left one X, which is
        // also its code for the upper one.
        const FOUR: [(f32, f32, KeyCode); 4] = [
            (0.5, 0.82, KeyCode::BTN_SOUTH),
            (0.82, 0.5, KeyCode::BTN_EAST),
            (0.18, 0.5, KeyCode::BTN_NORTH),
            (0.5, 0.18, KeyCode::BTN_WEST),
        ];
        // B is left of A there.
        const TWO: [(f32, f32, KeyCode); 2] = [
            (0.76, 0.32, KeyCode::BTN_EAST),
            (0.24, 0.68, KeyCode::BTN_SOUTH),
        ];
        match self {
            Self::Buttons => &FOUR,
            Self::Pair => &TWO,
            _ => &[],
        }
    }
}

/// What a finger does right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Hold {
    /// Direction of a stick or a cross, -1 to 1.
    x: f32,
    y: f32,
    key: Option<KeyCode>,
    /// The pull of a trigger.
    pulled: bool,
}

impl Part {
    fn sane(&self) -> Self {
        let number = |n: f32, least: f32, most: f32| {
            if n.is_finite() {
                n.clamp(least, most)
            } else {
                least
            }
        };
        Self {
            x: number(self.x, 0.0, 1024.0),
            y: number(self.y, 0.0, 600.0),
            size: number(self.size, 0.5, 2.0),
            ..self.clone()
        }
    }

    /// What a finger at this place means. `x` and `y` begin at the upper left
    /// corner of the part.
    fn touch(&self, x: f32, y: f32) -> Hold {
        let (w, h) = self.kind.extent();
        let (x, y) = (x / self.size / w, y / self.size / h);
        match self.kind {
            Kind::Cross => {
                let (x, y) = (x - 0.5, y - 0.5);
                if x.hypot(y) < 0.09 {
                    return Hold::default();
                }
                // Eight directions of the same size.
                let part = (y.atan2(x) / std::f32::consts::FRAC_PI_4).round();
                let angle = part * std::f32::consts::FRAC_PI_4;
                let step = |v: f32| if v.abs() > 0.5 { v.signum() } else { 0.0 };
                Hold {
                    x: step(angle.cos()),
                    y: step(angle.sin()),
                    ..Hold::default()
                }
            }
            Kind::Stick | Kind::RightStick => {
                let (x, y) = ((x - 0.5) / 0.36, (y - 0.5) / 0.36);
                let far = x.hypot(y);
                if far < REST {
                    return Hold::default();
                }
                let k = if far > 1.0 { 1.0 / far } else { 1.0 };
                Hold {
                    x: x * k,
                    y: y * k,
                    ..Hold::default()
                }
            }
            Kind::Buttons | Kind::Pair => {
                // The closest one, if it is close enough.
                let far = |s: &&(f32, f32, KeyCode)| ((x - s.0) * w).hypot((y - s.1) * h);
                let key = self
                    .kind
                    .spots()
                    .iter()
                    .min_by(|a, b| far(a).total_cmp(&far(b)))
                    .filter(|s| far(s) < 52.0)
                    .map(|s| s.2);
                Hold {
                    key,
                    ..Hold::default()
                }
            }
            Kind::L2 | Kind::R2 => Hold {
                pulled: true,
                ..Hold::default()
            },
            Kind::L => Hold {
                key: Some(KeyCode::BTN_TL),
                ..Hold::default()
            },
            Kind::R => Hold {
                key: Some(KeyCode::BTN_TR),
                ..Hold::default()
            },
            Kind::Select => Hold {
                key: Some(KeyCode::BTN_SELECT),
                ..Hold::default()
            },
            Kind::Start => Hold {
                key: Some(KeyCode::BTN_START),
                ..Hold::default()
            },
        }
    }

    fn draw(&self, holds: &[Hold], layout: &Layout, accent: Tone, scale: f32) -> Canvas {
        let (w, h) = self.kind.extent();
        let k = self.size;
        let mut c = Canvas::new(w * k, h * k, scale);
        let see = |t: Tone, share: f32| {
            Tone(
                t.0,
                t.1,
                t.2,
                (f32::from(t.3) * layout.opacity.clamp(0.15, 1.0) * share) as u8,
            )
        };
        let ink = see(Tone(250, 249, 245, 255), 0.92);
        let ground = see(Tone(20, 20, 19, 255), 0.5);
        let lit = see(accent, 1.0);
        let round = |c: &mut Canvas, x: f32, y: f32, r: f32, tone: Tone, line: Tone| {
            c.fill(x - r, y - r, 2.0 * r, 2.0 * r, r, tone);
            c.frame(x - r, y - r, 2.0 * r, 2.0 * r, r, line);
            c.frame(
                x - r + 1.0,
                y - r + 1.0,
                2.0 * r - 2.0,
                2.0 * r - 2.0,
                r - 1.0,
                line,
            );
        };
        match self.kind {
            Kind::Cross => {
                let arm = w * k / 3.0;
                let hold = holds.first().copied().unwrap_or_default();
                c.fill(arm, 2.0, arm, h * k - 4.0, 12.0 * k, ground);
                c.fill(2.0, arm, arm, arm, 12.0 * k, ground);
                c.fill(2.0 * arm - 2.0, arm, arm, arm, 12.0 * k, ground);
                for (icon, dx, dy) in [
                    ("raise", 0.0, -1.0),
                    ("lower", 0.0, 1.0),
                    ("back", -1.0, 0.0),
                    ("forward", 1.0, 0.0),
                ] {
                    let on = (dx != 0.0 && hold.x == dx) || (dy != 0.0 && hold.y == dy);
                    let (x, y) = (arm * (1.0 + dx), arm * (1.0 + dy));
                    if on {
                        c.fill(x + 3.0, y + 3.0, arm - 6.0, arm - 6.0, 10.0 * k, lit);
                    }
                    c.frame(x + 3.0, y + 3.0, arm - 6.0, arm - 6.0, 10.0 * k, ink);
                    let s = 30.0 * k;
                    c.icon(icon, x + (arm - s) / 2.0, y + (arm - s) / 2.0, s, ink);
                }
            }
            Kind::Stick | Kind::RightStick => {
                let hold = holds.first().copied().unwrap_or_default();
                let (mx, my) = (w * k / 2.0, h * k / 2.0);
                round(&mut c, mx, my, w * k / 2.0 - 2.0, ground, ink);
                let way = w * k * 0.27;
                let tone = if hold == Hold::default() {
                    see(Tone(250, 249, 245, 255), 0.6)
                } else {
                    lit
                };
                let (x, y) = (mx + hold.x * way, my + hold.y * way);
                round(&mut c, x, y, w * k * 0.21, tone, ink);
            }
            Kind::Buttons | Kind::Pair => {
                for (x, y, key) in self.kind.spots() {
                    let (x, y) = (x * w * k, y * h * k);
                    let r = 33.0 * k;
                    let on = holds.iter().any(|h| h.key == Some(*key));
                    round(&mut c, x, y, r, if on { lit } else { ground }, ink);
                    if layout.shapes && self.kind == Kind::Buttons {
                        shape(&mut c, *key, x, y, 13.0 * k, ink);
                    } else {
                        let letter = match (*key, self.kind) {
                            (KeyCode::BTN_SOUTH, Kind::Pair)
                            | (KeyCode::BTN_EAST, Kind::Buttons) => "B",
                            (KeyCode::BTN_SOUTH, _) | (KeyCode::BTN_EAST, _) => "A",
                            (KeyCode::BTN_NORTH, _) => "X",
                            _ => "Y",
                        };
                        c.text_middle(Face::Display, 26.0 * k, x, y + 9.0 * k, ink, letter);
                    }
                }
            }
            _ => {
                let on = !holds.is_empty();
                let (w, h) = (w * k, h * k);
                c.fill(
                    1.0,
                    1.0,
                    w - 2.0,
                    h - 2.0,
                    14.0 * k,
                    if on { lit } else { ground },
                );
                c.frame(1.0, 1.0, w - 2.0, h - 2.0, 14.0 * k, ink);
                c.frame(2.0, 2.0, w - 4.0, h - 4.0, 13.0 * k, ink);
                let size = if h > 50.0 * k { 21.0 } else { 17.0 } * k;
                c.text_middle(
                    Face::Strong,
                    size,
                    w / 2.0,
                    h / 2.0 + size * 0.36,
                    ink,
                    self.kind.label(),
                );
            }
        }
        c
    }
}

/// The signs of a controller without letters.
fn shape(c: &mut Canvas, key: KeyCode, x: f32, y: f32, r: f32, tone: Tone) {
    let points: &[(f32, f32)] = match key {
        KeyCode::BTN_SOUTH => {
            c.lines(&[(x - r, y - r), (x + r, y + r)], false, tone);
            &[(1.0, -1.0), (-1.0, 1.0)]
        }
        KeyCode::BTN_EAST => {
            c.ring(x, y, r * 1.1, tone);
            return;
        }
        KeyCode::BTN_NORTH => &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)],
        _ => &[(0.0, -1.15), (1.1, 0.85), (-1.1, 0.85)],
    };
    let points: Vec<(f32, f32)> = points.iter().map(|(a, b)| (x + a * r, y + b * r)).collect();
    c.lines(&points, points.len() > 2, tone);
}

/// The controller the kernel shows to other programs.
pub fn controller(name: &str) -> Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for key in [
        KeyCode::BTN_SOUTH,
        KeyCode::BTN_EAST,
        KeyCode::BTN_NORTH,
        KeyCode::BTN_WEST,
        KeyCode::BTN_TL,
        KeyCode::BTN_TR,
        KeyCode::BTN_SELECT,
        KeyCode::BTN_START,
        KeyCode::BTN_MODE,
        KeyCode::BTN_THUMBL,
        KeyCode::BTN_THUMBR,
    ] {
        keys.insert(key);
    }
    let stick = AbsInfo::new(0, -32768, 32767, 16, 128, 0);
    let trigger = AbsInfo::new(0, 0, 255, 0, 0, 0);
    let hat = AbsInfo::new(0, -1, 1, 0, 0, 0);
    let mut device = VirtualDevice::builder()
        .context("this user may not make a controller")?
        .name(name)
        // Every game knows this one.
        .input_id(InputId::new(BusType::BUS_USB, 0x045e, 0x028e, 0x0110))
        .with_keys(&keys)?;
    for (axis, info) in [
        (AbsoluteAxisCode::ABS_X, stick),
        (AbsoluteAxisCode::ABS_Y, stick),
        (AbsoluteAxisCode::ABS_RX, stick),
        (AbsoluteAxisCode::ABS_RY, stick),
        (AbsoluteAxisCode::ABS_Z, trigger),
        (AbsoluteAxisCode::ABS_RZ, trigger),
        (AbsoluteAxisCode::ABS_HAT0X, hat),
        (AbsoluteAxisCode::ABS_HAT0Y, hat),
    ] {
        device = device.with_absolute_axis(&UinputAbsSetup::new(axis, info))?;
    }
    Ok(device.build()?)
}

#[derive(Default)]
pub struct Pad {
    layout: Option<Layout>,
    device: Option<VirtualDevice>,
    /// Which part a finger is on, and what it does there.
    fingers: HashMap<i32, (usize, Hold)>,
    /// Keys and axes as the other programs know them.
    keys: HashMap<KeyCode, bool>,
    axes: HashMap<u16, i32>,
    /// When buttons that repeat change next, and whether they are down.
    beat: Option<(Instant, bool)>,
}

impl Pad {
    pub fn next(&self) -> Option<Instant> {
        self.beat.map(|(then, _)| then)
    }

    fn holds(&self, part: usize) -> Vec<Hold> {
        self.fingers
            .values()
            .filter(|(at, _)| *at == part)
            .map(|(_, hold)| *hold)
            .collect()
    }

    /// Keys and axes that belong to what all fingers do.
    fn wanted(&self) -> (HashMap<KeyCode, bool>, HashMap<u16, i32>) {
        let mut keys = HashMap::new();
        let mut axes = HashMap::new();
        let parts = self.layout.as_ref().map_or(&[][..], |l| &l.parts);
        let down = self.beat.is_none_or(|(_, down)| down);
        for (at, hold) in self.fingers.values() {
            let Some(part) = parts.get(*at) else { continue };
            if let Some(key) = hold.key {
                let on = !part.repeat || down;
                let known = keys.entry(key).or_insert(false);
                *known = *known || on;
            }
            let long = |v: f32| (v * 32767.0) as i32;
            let mut set = |axis: AbsoluteAxisCode, value: i32| axes.insert(axis.0, value);
            match part.kind {
                Kind::Cross => {
                    set(AbsoluteAxisCode::ABS_HAT0X, hold.x as i32);
                    set(AbsoluteAxisCode::ABS_HAT0Y, hold.y as i32);
                }
                Kind::Stick => {
                    set(AbsoluteAxisCode::ABS_X, long(hold.x));
                    set(AbsoluteAxisCode::ABS_Y, long(hold.y));
                }
                Kind::RightStick => {
                    set(AbsoluteAxisCode::ABS_RX, long(hold.x));
                    set(AbsoluteAxisCode::ABS_RY, long(hold.y));
                }
                Kind::L2 if hold.pulled => {
                    set(AbsoluteAxisCode::ABS_Z, 255);
                }
                Kind::R2 if hold.pulled => {
                    set(AbsoluteAxisCode::ABS_RZ, 255);
                }
                _ => {}
            }
        }
        (keys, axes)
    }

    /// Tells the kernel what is different now.
    fn send(&mut self) {
        let (keys, axes) = self.wanted();
        let mut events = Vec::new();
        for (key, on) in &keys {
            if self.keys.get(key).copied().unwrap_or(false) != *on {
                events.push(InputEvent::new(EventType::KEY.0, key.0, i32::from(*on)));
            }
        }
        for (key, on) in &self.keys {
            if *on && !keys.contains_key(key) {
                events.push(InputEvent::new(EventType::KEY.0, key.0, 0));
            }
        }
        for (axis, value) in &axes {
            if self.axes.get(axis).copied().unwrap_or(0) != *value {
                events.push(InputEvent::new(EventType::ABSOLUTE.0, *axis, *value));
            }
        }
        for (axis, value) in &self.axes {
            if *value != 0 && !axes.contains_key(axis) {
                events.push(InputEvent::new(EventType::ABSOLUTE.0, *axis, 0));
            }
        }
        self.keys = keys;
        self.axes = axes;
        if events.is_empty() {
            return;
        }
        if let Some(device) = &mut self.device {
            if let Err(e) = device.emit(&events) {
                eprintln!("the touch buttons do not work: {e}");
            }
        }
    }

    /// A button that repeats is held or not.
    fn mind_the_beat(&mut self) {
        let parts = self.layout.as_ref().map_or(&[][..], |l| &l.parts);
        let any = self
            .fingers
            .values()
            .any(|(at, hold)| hold.key.is_some() && parts.get(*at).is_some_and(|p| p.repeat));
        if !any {
            self.beat = None;
        } else if self.beat.is_none() {
            self.beat = Some((Instant::now() + REPEAT, true));
        }
    }
}

impl State {
    pub fn show_pad(&mut self, layout: Option<Layout>) {
        let layout = layout.filter(|l| !l.parts.is_empty()).map(|l| Layout {
            parts: l.parts.iter().take(12).map(Part::sane).collect(),
            ..l
        });
        if layout == self.pad.layout {
            return;
        }
        self.drop_pad();
        self.pad.layout = layout;
        if self.pad.layout.is_none() {
            // The game sees that the controller is unplugged.
            self.pad.device = None;
            return;
        }
        if self.pad.device.is_none() {
            match controller(NAME) {
                Ok(device) => self.pad.device = Some(device),
                Err(e) => {
                    eprintln!("no touch buttons: {e:#}");
                    self.pad.layout = None;
                    return;
                }
            }
        }
        self.draw_pad();
    }

    fn drop_pad(&mut self) {
        let count = self.pad.layout.as_ref().map_or(0, |l| l.parts.len());
        for part in 0..count {
            self.take_away(Role::Pad(part as u8));
        }
        self.pad.fingers.clear();
        self.pad.beat = None;
        self.pad.send();
    }

    /// Only over other programs.
    pub fn draw_pad(&mut self) {
        let count = self.pad.layout.as_ref().map_or(0, |l| l.parts.len());
        for part in 0..count {
            self.draw_part(part);
        }
    }

    fn draw_part(&mut self, at: usize) {
        let role = Role::Pad(at as u8);
        if !self.covered() {
            self.take_away(role);
            return;
        }
        let scale = self.scale();
        let accent = self.accent;
        let Some(layout) = &self.pad.layout else {
            return;
        };
        let Some(part) = layout.parts.get(at) else {
            return;
        };
        let (w, h) = part.kind.extent();
        // The whole screen counts, even if it is wider than the usual one.
        let (sw, sh) = self.size();
        let (x, y) = (part.x / 1024.0 * sw, part.y / 600.0 * sh);
        let corner = (
            (x - w * part.size * scale / 2.0).round() as i32,
            (y - h * part.size * scale / 2.0).round() as i32,
        );
        let canvas = part.draw(&self.pad.holds(at), layout, accent, scale);
        let place = Place {
            anchor: Anchor::Top | Anchor::Left,
            margin: 0,
            corner: Some(corner),
            exclusive: false,
            touch: true,
        };
        self.put(role, place, canvas);
    }

    pub fn pad_touched(&mut self, part: u8, finger: i32, x: f64, y: f64) {
        let at = usize::from(part);
        let Some(one) = self.pad.layout.as_ref().and_then(|l| l.parts.get(at)) else {
            return;
        };
        let hold = one.touch(x as f32, y as f32);
        if self.pad.fingers.insert(finger, (at, hold)) == Some((at, hold)) {
            return;
        }
        self.pad.mind_the_beat();
        self.pad.send();
        self.draw_part(at);
    }

    pub fn pad_released(&mut self, finger: i32) {
        if let Some((at, _)) = self.pad.fingers.remove(&finger) {
            self.pad.mind_the_beat();
            self.pad.send();
            self.draw_part(at);
        }
    }

    pub fn pad_tick(&mut self, now: Instant) {
        if let Some((then, down)) = self.pad.beat.filter(|(then, _)| *then <= now) {
            self.pad.beat = Some((then.max(now - REPEAT) + REPEAT, !down));
            self.pad.send();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(kind: Kind) -> Part {
        Part {
            kind,
            x: 200.0,
            y: 400.0,
            size: 1.0,
            repeat: false,
        }
    }

    #[test]
    fn a_cross_has_eight_directions() {
        let cross = part(Kind::Cross);
        let at = |x: f32, y: f32| {
            let hold = cross.touch(x, y);
            (hold.x, hold.y)
        };
        assert_eq!(at(88.0, 10.0), (0.0, -1.0));
        assert_eq!(at(170.0, 88.0), (1.0, 0.0));
        assert_eq!(at(20.0, 150.0), (-1.0, 1.0));
        assert_eq!(at(88.0, 88.0), (0.0, 0.0));
        // Still down, although the finger has left it.
        assert_eq!(at(88.0, 400.0), (0.0, 1.0));
    }

    #[test]
    fn a_stick_goes_no_further_than_its_edge() {
        let stick = part(Kind::Stick);
        let far = stick.touch(1000.0, 82.0);
        assert!((far.x - 1.0).abs() < 0.01 && far.y.abs() < 0.01);
        let half = stick.touch(82.0 + 164.0 * 0.18, 82.0);
        assert!((half.x - 0.5).abs() < 0.01);
        assert_eq!(stick.touch(84.0, 82.0), Hold::default());
    }

    #[test]
    fn finds_the_button_below_the_finger() {
        let four = Part {
            size: 2.0,
            ..part(Kind::Buttons)
        };
        assert_eq!(four.touch(196.0, 330.0).key, Some(KeyCode::BTN_SOUTH));
        assert_eq!(four.touch(330.0, 196.0).key, Some(KeyCode::BTN_EAST));
        assert_eq!(four.touch(0.0, 0.0).key, None);
        assert_eq!(
            part(Kind::Pair).touch(144.0, 48.0).key,
            Some(KeyCode::BTN_EAST)
        );
    }

    #[test]
    fn several_fingers_make_one_controller() {
        let mut pad = Pad {
            layout: Some(Layout {
                parts: vec![part(Kind::Stick), part(Kind::Buttons), part(Kind::R2)],
                opacity: 1.0,
                shapes: false,
            }),
            ..Pad::default()
        };
        let parts = pad.layout.as_ref().unwrap().parts.clone();
        pad.fingers.insert(1, (0, parts[0].touch(1000.0, 82.0)));
        pad.fingers.insert(2, (1, parts[1].touch(98.0, 160.0)));
        pad.fingers.insert(3, (2, parts[2].touch(10.0, 10.0)));
        pad.send();
        assert_eq!(pad.axes[&AbsoluteAxisCode::ABS_X.0], 32767);
        assert_eq!(pad.axes[&AbsoluteAxisCode::ABS_RZ.0], 255);
        assert!(pad.keys[&KeyCode::BTN_SOUTH]);
        pad.fingers.remove(&2);
        pad.fingers.remove(&3);
        pad.send();
        assert!(pad.keys.is_empty() && !pad.axes.contains_key(&AbsoluteAxisCode::ABS_RZ.0));
    }

    #[test]
    fn a_repeating_button_goes_up_and_down() {
        let mut pad = Pad {
            layout: Some(Layout {
                parts: vec![Part {
                    repeat: true,
                    ..part(Kind::Buttons)
                }],
                opacity: 1.0,
                shapes: true,
            }),
            ..Pad::default()
        };
        let hold = pad.layout.as_ref().unwrap().parts[0].touch(98.0, 160.0);
        pad.fingers.insert(1, (0, hold));
        pad.mind_the_beat();
        assert!(pad.wanted().0[&KeyCode::BTN_SOUTH]);
        pad.beat = pad.beat.map(|(then, _)| (then, false));
        assert!(!pad.wanted().0[&KeyCode::BTN_SOUTH]);
        pad.fingers.clear();
        pad.mind_the_beat();
        assert!(pad.next().is_none());
    }

    #[test]
    fn draws_every_part() {
        let layout: Layout = serde_json::from_str(
            r#"{"opacity":0.8,"shapes":true,"parts":[{"kind":"cross","x":100,"y":300},{"kind":"right-stick","x":1,"y":1,"size":1.5},
                {"kind":"buttons","x":900,"y":300,"repeat":true},{"kind":"pair","x":5,"y":5},{"kind":"l2","x":5,"y":5},{"kind":"start","x":5,"y":5}]}"#,
        )
        .unwrap();
        for one in &layout.parts {
            let canvas = one.draw(
                &[one.touch(10.0, 10.0)],
                &layout,
                Tone(232, 112, 58, 255),
                1.0,
            );
            assert!(canvas.into_bytes().iter().any(|b| *b > 0), "{:?}", one.kind);
        }
    }
}
