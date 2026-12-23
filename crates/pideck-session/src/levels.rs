//! Small things on top: volume and brightness after a key, readings in a
//! corner and warmer colours at night.

use std::time::{Duration, Instant};

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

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
            until: Instant::now() + SHOWN,
        }
    }

    pub fn draw(&self, scale: f32, accent: Tone) -> Canvas {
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

/// Three curves with `size` steps each, 16 bit per step.
pub fn gamma_table(kelvin: u32, size: usize) -> Vec<u8> {
    let last = size.max(2) - 1;
    glow(kelvin)
        .iter()
        .flat_map(|share| {
            (0..size).flat_map(move |i| {
                let value = i as f64 / last as f64 * share * 65_535.0;
                (value.round() as u16).to_ne_bytes()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_light_has_less_blue() {
        let [red, green, blue] = glow(3400);
        assert!((red - 1.0).abs() < 1e-9 && green > blue && blue > 0.3);
        assert!(glow(6600).iter().all(|share| *share > 0.99));
        let table = gamma_table(3400, 256);
        assert_eq!(table.len(), 256 * 3 * 2);
        assert_eq!(table[510..512], u16::MAX.to_ne_bytes());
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
