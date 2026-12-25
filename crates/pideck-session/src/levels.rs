//! Small things on top: volume and brightness after a key, readings in a
//! corner. And the colours of the whole picture.

use std::time::{Duration, Instant};

use serde::Deserialize;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::card::Matrix;
use crate::link::{Corner, Reading};
use crate::paint::{Canvas, ERROR, Face, GROUND, LINE, QUIET, SURFACE, TEXT, Tone, width};
use crate::screen::Place;

const SHOWN: Duration = Duration::from_millis(1600);

/// A bar with a value, for example the volume.
pub struct Level {
    icon: String,
    /// Between 0 and 1.
    value: f32,
    text: String,
    /// The number of a space and how many there are, instead of a bar.
    spaces: Option<(u32, u32)>,
    pub until: Instant,
}

impl Level {
    pub const PLACE: Place = Place {
        anchor: Anchor::Bottom,
        margin: 56,
        corner: None,
        exclusive: false,
        touch: false,
    };

    pub fn new(icon: String, value: f32, text: String) -> Self {
        Self {
            icon,
            value: value.clamp(0.0, 1.0),
            text,
            spaces: None,
            until: Instant::now() + SHOWN,
        }
    }

    pub fn spaces(now: u32, count: u32) -> Self {
        Self {
            spaces: Some((now, count)),
            until: Instant::now() + SHOWN * 2 / 3,
            ..Self::new(String::new(), 0.0, String::new())
        }
    }

    pub fn draw(&self, scale: f32, accent: Tone) -> Canvas {
        if let Some((now, count)) = self.spaces {
            return Self::draw_spaces(now, count, scale, accent);
        }
        let (w, h) = (320.0, 60.0);
        let mut c = Canvas::new(w, h, scale);
        c.fill(0.0, 0.0, w, h, 14.0, SURFACE);
        c.frame(0.0, 0.0, w, h, 14.0, LINE);
        c.icon(&self.icon, 18.0, 17.0, 26.0, TEXT);
        c.slashes(60.0, 21.0, 180.0, 18.0, self.value, accent);
        c.text_right(Face::Display, 17.0, w - 18.0, 36.0, TEXT, &self.text);
        c
    }
}

impl Level {
    fn draw_spaces(now: u32, count: u32, scale: f32, accent: Tone) -> Canvas {
        const SIDE: f32 = 40.0;
        const GAP: f32 = 8.0;
        let (w, h) = (count as f32 * (SIDE + GAP) - GAP + 20.0, SIDE + 20.0);
        let mut c = Canvas::new(w, h, scale);
        c.fill(0.0, 0.0, w, h, 14.0, SURFACE);
        c.frame(0.0, 0.0, w, h, 14.0, LINE);
        for number in 1..=count {
            let x = 10.0 + (number - 1) as f32 * (SIDE + GAP);
            let here = number == now;
            if here {
                c.fill(x, 10.0, SIDE, SIDE, 8.0, accent);
            } else {
                c.frame(x, 10.0, SIDE, SIDE, 8.0, LINE);
            }
            let text = number.to_string();
            let left = x + (SIDE - width(Face::Display, 18.0, &text)) / 2.0;
            c.text(
                Face::Display,
                18.0,
                left,
                36.5,
                if here { GROUND } else { QUIET },
                &text,
            );
        }
        c
    }
}

/// Readings in a corner, like a game shows its frame rate.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub corner: Corner,
    pub readings: Vec<Reading>,
}

impl Values {
    pub fn place(&self) -> Place {
        Place {
            anchor: match self.corner {
                Corner::TopLeft => Anchor::Top | Anchor::Left,
                Corner::TopRight => Anchor::Top | Anchor::Right,
                Corner::BottomLeft => Anchor::Bottom | Anchor::Left,
                Corner::BottomRight => Anchor::Bottom | Anchor::Right,
            },
            margin: 10,
            corner: None,
            exclusive: false,
            touch: false,
        }
    }

    pub fn draw(&self, scale: f32, accent: Tone) -> Canvas {
        const SIZE: f32 = 14.0;
        const GAP: f32 = 14.0;
        // Numbers change all the time, the box should not.
        let wide = |text: &str| (width(Face::Display, SIZE, text) / 8.0).ceil() * 8.0;
        let sum: f32 = self.readings.iter().map(|r| wide(&r.text) + GAP).sum();
        let (w, h) = ((sum + 10.0).max(24.0), 30.0);
        let mut c = Canvas::new(w, h, scale);
        c.fill(0.0, 0.0, w, h, 7.0, GROUND);
        let mut x = 12.0;
        for reading in &self.readings {
            let tone = match reading.tone.as_deref() {
                Some("accent") => accent,
                Some("error") => ERROR,
                Some("quiet") => QUIET,
                _ => TEXT,
            };
            c.text(Face::Display, SIZE, x, 20.0, tone, &reading.text);
            x += wide(&reading.text) + GAP;
        }
        c
    }
}

/// The colour of a glowing body, as shares of red, green and blue.
fn glow(kelvin: u32) -> [f64; 3] {
    let t = f64::from(kelvin.clamp(1500, 6600)) / 100.0;
    let green = 99.470_802_586_1 * t.ln() - 161.119_568_166_1;
    let blue = if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    [
        1.0,
        (green / 255.0).clamp(0.0, 1.0),
        (blue / 255.0).clamp(0.0, 1.0),
    ]
}

/// How bright red, green and blue seem to be.
const GREY: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// What the user changes about the picture. The plain values do nothing.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Colours {
    /// 0 to 1, dark gets darker and light gets lighter.
    pub contrast: f64,
    /// Everything below this share becomes black.
    pub black: f64,
    /// -1 to 1, darker or lighter between black and white.
    pub mid: f64,
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    /// 0 for grey, 1 for the colours as they are.
    pub saturation: f64,
    /// Brightness, for screens without a control of their own.
    pub level: f64,
}

impl Default for Colours {
    fn default() -> Self {
        Self {
            contrast: 0.0,
            black: 0.0,
            mid: 0.0,
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            saturation: 1.0,
            level: 1.0,
        }
    }
}

impl Colours {
    /// Nothing may make the screen so dark that nobody finds the way back.
    pub fn sane(self) -> Self {
        let number = |n: f64, least: f64, most: f64, usual: f64| {
            if n.is_finite() {
                n.clamp(least, most)
            } else {
                usual
            }
        };
        Self {
            contrast: number(self.contrast, 0.0, 1.0, 0.0),
            black: number(self.black, 0.0, 0.25, 0.0),
            mid: number(self.mid, -1.0, 1.0, 0.0),
            red: number(self.red, 0.5, 1.0, 1.0),
            green: number(self.green, 0.5, 1.0, 1.0),
            blue: number(self.blue, 0.5, 1.0, 1.0),
            saturation: number(self.saturation, 0.0, 2.0, 1.0),
            level: number(self.level, 0.15, 1.0, 1.0),
        }
    }

    /// What becomes of a value between 0 and 1, the same for each colour.
    fn curve(&self, value: f64) -> f64 {
        let deep = ((value - self.black) / (1.0 - self.black)).max(0.0);
        let mid = deep.powf((-self.mid).exp2());
        // Steeper in the middle, flat at both ends, so nothing is cut off.
        let steep = mid * mid * (3.0 - 2.0 * mid);
        mid + (steep - mid) * self.contrast
    }

    /// What a matrix has to do. `whole` if there are no curves to take care of
    /// everything but the saturation. Nothing if the colours stay the same.
    pub fn matrix(&self, kelvin: Option<u32>, whole: bool) -> Option<Matrix> {
        let glow = kelvin.map_or([1.0; 3], glow);
        let own = [self.red, self.green, self.blue];
        let mut matrix = [[0.0; 3]; 3];
        for (to, row) in matrix.iter_mut().enumerate() {
            let share = if whole {
                glow[to] * own[to] * self.level
            } else {
                1.0
            };
            for (from, cell) in row.iter_mut().enumerate() {
                let same = if from == to { self.saturation } else { 0.0 };
                *cell = share * (same + (1.0 - self.saturation) * GREY[from]);
            }
        }
        let plain = |to: usize, from: usize| if to == from { 1.0 } else { 0.0 };
        let changed = (0..9).any(|i| (matrix[i / 3][i % 3] - plain(i / 3, i % 3)).abs() > 1e-6);
        changed.then_some(matrix)
    }

    /// Three curves with `size` steps each, 16 bit per step.
    pub fn table(&self, kelvin: Option<u32>, size: usize) -> Vec<u8> {
        let last = size.max(2) - 1;
        let glow = kelvin.map_or([1.0; 3], glow);
        let own = [self.red, self.green, self.blue];
        glow.iter()
            .zip(own)
            .flat_map(|(glow, own)| {
                let share = glow * own * self.level * 65_535.0;
                (0..size).flat_map(move |i| {
                    let value = self.curve(i as f64 / last as f64) * share;
                    (value.round() as u16).to_ne_bytes()
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_light_has_less_blue() {
        let [red, green, blue] = glow(3400);
        assert!((red - 1.0).abs() < 1e-9 && green > blue && blue > 0.3);
        assert!(glow(6600).iter().all(|share| *share > 0.99));
        let table = Colours::default().table(Some(3400), 256);
        assert_eq!(table.len(), 256 * 3 * 2);
        assert_eq!(table[510..512], u16::MAX.to_ne_bytes());
    }

    #[test]
    fn colours_get_stronger_without_losing_steps() {
        let plain = Colours::default();
        for i in 0..=10 {
            let x = f64::from(i) / 10.0;
            assert!((plain.curve(x) - x).abs() < 1e-9);
        }
        let strong = Colours {
            contrast: 1.0,
            black: 0.08,
            mid: -0.3,
            ..plain
        };
        assert!(strong.curve(0.05) == 0.0 && (strong.curve(1.0) - 1.0).abs() < 1e-9);
        assert!(strong.curve(0.3) < 0.3 && strong.curve(0.92) > 0.9);
        let steps: Vec<f64> = (10..=100)
            .map(|i| strong.curve(f64::from(i) / 100.0))
            .collect();
        assert!(steps.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn grey_stays_grey_in_richer_colours() {
        let rich = Colours {
            saturation: 1.4,
            ..Colours::default()
        };
        assert_eq!(Colours::default().matrix(None, true), None);
        let matrix = rich.matrix(None, false).unwrap();
        for row in matrix {
            assert!((row.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
        assert!(matrix[0][0] > 1.0 && matrix[0][1] < 0.0);
        // Warm light goes the same way if there are no curves.
        let warm = Colours::default().matrix(Some(3400), true).unwrap();
        assert!((warm[0][0] - 1.0).abs() < 1e-9 && warm[2][2] < 0.7 && warm[1][0] == 0.0);
        assert_eq!(Colours::default().matrix(Some(3400), false), None);
    }

    #[test]
    fn the_picture_never_disappears() {
        let gone = Colours {
            contrast: 9.0,
            black: 1.0,
            mid: f64::NAN,
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            saturation: 90.0,
            level: 0.0,
        }
        .sane();
        let white = gone.curve(1.0) * gone.red * gone.level;
        assert!(white > 0.07 && gone.mid == 0.0 && gone.black <= 0.25);
    }

    #[test]
    fn the_box_does_not_tremble() {
        let values = |text: &str| {
            Values {
                corner: Corner::TopLeft,
                readings: vec![Reading {
                    text: text.into(),
                    tone: None,
                }],
            }
            .draw(1.0, TEXT)
            .pixels
            .width()
        };
        assert_eq!(values("58 °C"), values("61 °C"));
    }
}
