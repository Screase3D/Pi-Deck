//! A keyboard on the screen, with everything a programmer needs.

use std::os::fd::AsFd;
use std::time::Instant;

use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::input;
use crate::link::{News, tell};
use crate::paint::{Canvas, Face, GROUND, LINE, QUIET, RAISED, SURFACE, TEXT, Tone, width};
use crate::screen::{Place, Role, State, memory};

const WIDE: f32 = 1024.0;
const EDGE: f32 = 8.0;
const GAP: f32 = 5.0;
const HIGH: f32 = 43.0;
const ROWS: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Normal,
    /// Stays down until the next key, a second touch holds it.
    Modifier(u32),
    Hide,
}

const SHIFT: u32 = 1;
const CONTROL: u32 = 4;
const ALT: u32 = 8;
const SUPER: u32 = 64;
const LEVEL3: u32 = 128;

/// A key with its number in Linux and what is written on it.
#[derive(Clone, Copy, Debug)]
struct Key {
    code: u32,
    /// Alone, with Shift and with `AltGr`.
    marks: [&'static str; 3],
    /// Width, 1 is a letter.
    units: f32,
    kind: Kind,
}

const fn key(code: u32, low: &'static str, up: &'static str, third: &'static str) -> Key {
    Key {
        code,
        marks: [low, up, third],
        units: 1.0,
        kind: Kind::Normal,
    }
}

const fn wide(code: u32, mark: &'static str, units: f32) -> Key {
    Key {
        code,
        marks: [mark, "", ""],
        units,
        kind: Kind::Normal,
    }
}

const fn modifier(code: u32, mark: &'static str, units: f32, mask: u32) -> Key {
    Key {
        code,
        marks: [mark, "", ""],
        units,
        kind: Kind::Modifier(mask),
    }
}

const HIDE: Key = Key {
    code: 0,
    marks: ["⌄", "", ""],
    units: 1.25,
    kind: Kind::Hide,
};

type Row = &'static [Key];

#[rustfmt::skip]
const GERMAN: [Row; 5] = [
    &[key(41, "^", "°", ""), key(2, "1", "!", ""), key(3, "2", "\"", "²"), key(4, "3", "§", "³"), key(5, "4", "$", ""),
      key(6, "5", "%", ""), key(7, "6", "&", ""), key(8, "7", "/", "{"), key(9, "8", "(", "["), key(10, "9", ")", "]"),
      key(11, "0", "=", "}"), key(12, "ß", "?", "\\"), key(13, "´", "`", ""), wide(14, "⌫", 1.75)],
    &[wide(15, "Tab", 1.4), key(16, "q", "Q", "@"), key(17, "w", "W", ""), key(18, "e", "E", "€"), key(19, "r", "R", ""),
      key(20, "t", "T", ""), key(21, "z", "Z", ""), key(22, "u", "U", ""), key(23, "i", "I", ""), key(24, "o", "O", ""),
      key(25, "p", "P", ""), key(26, "ü", "Ü", ""), key(27, "+", "*", "~"), wide(111, "Entf", 1.35)],
    &[wide(1, "Esc", 1.65), key(30, "a", "A", ""), key(31, "s", "S", ""), key(32, "d", "D", ""), key(33, "f", "F", ""),
      key(34, "g", "G", ""), key(35, "h", "H", ""), key(36, "j", "J", ""), key(37, "k", "K", ""), key(38, "l", "L", ""),
      key(39, "ö", "Ö", ""), key(40, "ä", "Ä", ""), key(43, "#", "'", ""), wide(28, "Enter", 2.1)],
    &[modifier(42, "Shift", 1.6, SHIFT), key(86, "<", ">", "|"), key(44, "y", "Y", ""), key(45, "x", "X", ""),
      key(46, "c", "C", ""), key(47, "v", "V", ""), key(48, "b", "B", ""), key(49, "n", "N", ""), key(50, "m", "M", "µ"),
      key(51, ",", ";", ""), key(52, ".", ":", ""), key(53, "-", "_", ""), wide(103, "↑", 1.0), modifier(54, "Shift", 1.15, SHIFT)],
    &[modifier(29, "Strg", 1.4, CONTROL), modifier(125, "Super", 1.4, SUPER), modifier(56, "Alt", 1.2, ALT), wide(57, "", 5.4),
      modifier(100, "AltGr", 1.4, LEVEL3), wide(105, "←", 1.0), wide(108, "↓", 1.0), wide(106, "→", 1.0), HIDE],
];

#[rustfmt::skip]
const ENGLISH: [Row; 5] = [
    &[key(41, "`", "~", ""), key(2, "1", "!", ""), key(3, "2", "@", ""), key(4, "3", "#", ""), key(5, "4", "$", ""),
      key(6, "5", "%", ""), key(7, "6", "^", ""), key(8, "7", "&", ""), key(9, "8", "*", ""), key(10, "9", "(", ""),
      key(11, "0", ")", ""), key(12, "-", "_", ""), key(13, "=", "+", ""), wide(14, "⌫", 1.75)],
    &[wide(15, "Tab", 1.4), key(16, "q", "Q", ""), key(17, "w", "W", ""), key(18, "e", "E", ""), key(19, "r", "R", ""),
      key(20, "t", "T", ""), key(21, "y", "Y", ""), key(22, "u", "U", ""), key(23, "i", "I", ""), key(24, "o", "O", ""),
      key(25, "p", "P", ""), key(26, "[", "{", ""), key(27, "]", "}", ""), key(43, "\\", "|", "")],
    &[wide(1, "Esc", 1.65), key(30, "a", "A", ""), key(31, "s", "S", ""), key(32, "d", "D", ""), key(33, "f", "F", ""),
      key(34, "g", "G", ""), key(35, "h", "H", ""), key(36, "j", "J", ""), key(37, "k", "K", ""), key(38, "l", "L", ""),
      key(39, ";", ":", ""), key(40, "'", "\"", ""), wide(28, "Enter", 2.1)],
    &[modifier(42, "Shift", 1.9, SHIFT), key(44, "z", "Z", ""), key(45, "x", "X", ""), key(46, "c", "C", ""),
      key(47, "v", "V", ""), key(48, "b", "B", ""), key(49, "n", "N", ""), key(50, "m", "M", ""), key(51, ",", "<", ""),
      key(52, ".", ">", ""), key(53, "/", "?", ""), wide(103, "↑", 1.0), wide(111, "Del", 1.2)],
    &[modifier(29, "Ctrl", 1.4, CONTROL), modifier(125, "Super", 1.4, SUPER), modifier(56, "Alt", 1.2, ALT), wide(57, "", 5.4),
      modifier(100, "AltGr", 1.4, LEVEL3), wide(105, "←", 1.0), wide(108, "↓", 1.0), wide(106, "→", 1.0), HIDE],
];

#[derive(Clone, Copy)]
struct Spot {
    key: Key,
    x: f32,
    y: f32,
    w: f32,
}

fn spots(rows: &[Row; 5]) -> Vec<Spot> {
    let mut all = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let units: f32 = row.iter().map(|k| k.units).sum();
        let one = (WIDE - 2.0 * EDGE - GAP * (row.len() - 1) as f32) / units;
        let mut x = EDGE;
        for key in *row {
            let w = one * key.units;
            all.push(Spot {
                key: *key,
                x,
                y: EDGE + r as f32 * (HIGH + GAP),
                w,
            });
            x += w + GAP;
        }
    }
    all
}

#[derive(Default)]
pub struct Keys {
    keyboard: Option<ZwpVirtualKeyboardV1>,
    spots: Vec<Spot>,
    begun: Option<Instant>,
    /// Finger and the key below it.
    down: Vec<(i32, usize)>,
    /// Modifiers for the next key and those that stay.
    once: u32,
    held: u32,
    /// The screen may have another size now.
    pub stale: bool,
}

impl Keys {
    fn shown(&self) -> bool {
        self.keyboard.is_some()
    }

    fn mods(&self) -> u32 {
        self.once | self.held
    }

    fn time(&self) -> u32 {
        self.begun.map_or(0, |b| {
            b.elapsed().as_millis().min(u128::from(u32::MAX)) as u32
        })
    }

    fn send_mods(&self) {
        if let Some(keyboard) = &self.keyboard {
            keyboard.modifiers(self.mods(), 0, 0, 0);
        }
    }

    fn send(&self, code: u32, pressed: bool) {
        if let Some(keyboard) = &self.keyboard {
            keyboard.key(self.time(), code, pressed.into());
        }
    }

    fn draw(&self, scale: f32, accent: Tone) -> Canvas {
        let height = 2.0 * EDGE + ROWS * HIGH + (ROWS - 1.0) * GAP;
        let mut c = Canvas::new(WIDE, height, scale);
        c.fill(0.0, 0.0, WIDE, height, 0.0, GROUND);
        c.fill(0.0, 0.0, WIDE, 1.0, 0.0, LINE);
        let mods = self.mods();
        for (i, spot) in self.spots.iter().enumerate() {
            let Spot { key, x, y, w } = *spot;
            let down = self.down.iter().any(|(_, k)| *k == i);
            let lit = down || matches!(key.kind, Kind::Modifier(m) if mods & m != 0);
            let normal = key.kind == Kind::Normal && !key.marks[1].is_empty();
            c.fill(
                x,
                y,
                w,
                HIGH,
                7.0,
                if lit {
                    accent
                } else if normal {
                    RAISED
                } else {
                    SURFACE
                },
            );
            if !lit {
                c.frame(x, y, w, HIGH, 7.0, LINE);
            }
            let ink = if lit { Tone(26, 14, 7, 255) } else { TEXT };
            let [low, up, third] = key.marks;
            let mark = match mods {
                m if m & LEVEL3 != 0 && normal => third,
                m if m & SHIFT != 0 && normal => up,
                _ => low,
            };
            let (middle, base) = (x + w / 2.0, y + HIGH / 2.0 + 6.0);
            match (mark, key.kind) {
                ("⌫", _) => c.icon("backspace", middle - 12.0, y + 9.5, 24.0, ink),
                (_, Kind::Hide) => c.icon("keyboard-hide", middle - 12.0, y + 9.5, 24.0, ink),
                ("↑" | "↓" | "←" | "→", _) => {
                    arrow(&mut c, mark, middle, y + HIGH / 2.0, ink)
                }
                _ => c.text_middle(
                    Face::Strong,
                    if normal { 18.0 } else { 14.0 },
                    middle,
                    base,
                    ink,
                    mark,
                ),
            }
            // What the key can do otherwise, small in the corners.
            if normal && mods & (SHIFT | LEVEL3) == 0 {
                let letter = low.chars().all(char::is_alphabetic) && low != "ß";
                if !letter {
                    c.text(Face::Text, 11.0, x + 6.0, y + 14.0, QUIET, up);
                }
                if !third.is_empty() {
                    let right = x + w - 6.0 - width(Face::Text, 11.0, third);
                    c.text(Face::Text, 11.0, right, y + HIGH - 6.0, accent, third);
                }
            }
        }
        c
    }
}

/// The font has no arrows.
fn arrow(c: &mut Canvas, which: &str, x: f32, y: f32, tone: Tone) {
    match which {
        "←" => c.icon("back", x - 10.0, y - 10.0, 20.0, tone),
        "→" => c.icon("forward", x - 10.0, y - 10.0, 20.0, tone),
        "↑" => c.icon("raise", x - 10.0, y - 10.0, 20.0, tone),
        _ => c.icon("lower", x - 10.0, y - 10.0, 20.0, tone),
    }
}

/// The layout the user has, resolved by the compositor.
pub fn keymap(layout: &str, variant: &str) -> String {
    let symbols = if variant.is_empty() {
        format!("pc+{layout}+inet(evdev)")
    } else {
        format!("pc+{layout}({variant})+inet(evdev)")
    };
    format!(
        "xkb_keymap {{\n xkb_keycodes {{ include \"evdev+aliases(qwerty)\" }};\n \
         xkb_types {{ include \"complete\" }};\n xkb_compat {{ include \"complete\" }};\n \
         xkb_symbols {{ include \"{symbols}\" }};\n}};\n"
    )
}

impl State {
    pub fn show_keys(&mut self, wanted: bool) {
        if wanted == self.keys.shown() {
            return;
        }
        if wanted {
            let Some(keyboard) = self.virtual_keyboard() else {
                eprintln!("the compositor allows no keyboard on the screen");
                return;
            };
            let settings = input::stored().keyboard();
            let first = |name: &str| {
                let value = settings.iter().find(|(k, _)| *k == name);
                let list = value.map_or("", |(_, v)| v.as_str());
                list.split(',').next().unwrap_or_default().to_owned()
            };
            let layout = Some(first("XKB_DEFAULT_LAYOUT"))
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| "us".into());
            let mut text = keymap(&layout, &first("XKB_DEFAULT_VARIANT")).into_bytes();
            text.push(0);
            match memory("pideck-keymap", &text) {
                Ok(file) => keyboard.keymap(1, file.as_fd(), text.len() as u32),
                Err(e) => {
                    eprintln!("no keyboard: {e:#}");
                    return;
                }
            }
            let german = ["de", "at", "ch"].contains(&layout.as_str());
            self.keys = Keys {
                keyboard: Some(keyboard),
                spots: spots(if german { &GERMAN } else { &ENGLISH }),
                begun: Some(Instant::now()),
                ..Keys::default()
            };
            self.draw_keys();
        } else {
            for (_, at) in std::mem::take(&mut self.keys.down) {
                self.keys.send(self.keys.spots[at].key.code, false);
            }
            if let Some(keyboard) = self.keys.keyboard.take() {
                keyboard.modifiers(0, 0, 0, 0);
                keyboard.destroy();
            }
            self.take_away(Role::Keys);
        }
        tell(&News::Keyboard(wanted));
    }

    /// The user has chosen another layout.
    pub fn new_layout(&mut self) {
        if self.keys.shown() {
            self.show_keys(false);
            self.show_keys(true);
        }
    }

    pub fn draw_keys(&mut self) {
        self.keys.stale = false;
        if !self.keys.shown() {
            return;
        }
        // Always as wide as the screen, whatever its shape.
        let scale = self.size().0 / WIDE;
        let canvas = self.keys.draw(scale, self.accent);
        let place = Place {
            anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
            margin: 0,
            corner: None,
            exclusive: true,
            touch: true,
        };
        self.put(Role::Keys, place, canvas);
    }

    /// The coordinates are those of 1024 × 600.
    pub fn key_down(&mut self, finger: i32, x: f32, y: f32) {
        let k = self.scale() * WIDE / self.size().0;
        let (x, y) = (x * k, y * k);
        let half = GAP / 2.0;
        let hit = self.keys.spots.iter().position(|s| {
            (s.x - half..s.x + s.w + half).contains(&x)
                && (s.y - half..s.y + HIGH + half).contains(&y)
        });
        let Some(at) = hit else { return };
        let key = self.keys.spots[at].key;
        match key.kind {
            Kind::Hide => {}
            Kind::Modifier(mask) => {
                let keys = &mut self.keys;
                if keys.held & mask != 0 {
                    keys.held &= !mask;
                } else if keys.once & mask != 0 {
                    keys.once &= !mask;
                    keys.held |= mask;
                } else {
                    keys.once |= mask;
                }
                keys.send_mods();
            }
            Kind::Normal => self.keys.send(key.code, true),
        }
        self.keys.down.push((finger, at));
        self.draw_keys();
    }

    pub fn key_up(&mut self, finger: i32) {
        let Some(at) = self.keys.down.iter().position(|(f, _)| *f == finger) else {
            return;
        };
        let (_, at) = self.keys.down.remove(at);
        let key = self.keys.spots[at].key;
        match key.kind {
            Kind::Hide => {
                self.show_keys(false);
                return;
            }
            Kind::Modifier(_) => {}
            Kind::Normal => {
                self.keys.send(key.code, false);
                if self.keys.once != 0 {
                    self.keys.once = 0;
                    self.keys.send_mods();
                }
            }
        }
        self.draw_keys();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_fill_the_width() {
        for rows in [&GERMAN, &ENGLISH] {
            let all = spots(rows);
            for row in 0..5 {
                let y = EDGE + row as f32 * (HIGH + GAP);
                let last = all.iter().rfind(|s| (s.y - y).abs() < 0.1).unwrap();
                assert!((last.x + last.w - (WIDE - EDGE)).abs() < 0.1);
            }
            // Large enough for a finger.
            assert!(
                all.iter().all(|s| s.w > 40.0),
                "{:?}",
                all.iter().map(|s| s.w as i32).min()
            );
        }
    }

    #[test]
    fn draws_every_key() {
        let keys = Keys {
            spots: spots(&GERMAN),
            once: SHIFT,
            ..Keys::default()
        };
        let canvas = keys.draw(1.0, TEXT);
        assert_eq!(canvas.pixels.width(), 1024);
    }

    #[test]
    fn asks_for_the_layout_of_the_user() {
        assert!(keymap("de", "nodeadkeys").contains("pc+de(nodeadkeys)+inet(evdev)"));
        assert!(keymap("us", "").contains("pc+us+inet(evdev)"));
    }
}
