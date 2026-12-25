//! A bar along the edge, for those who want to see the time and the
//! workspaces all the time. Programs make room for it. While one fills the whole
//! screen it is not to be seen. What it shows at its end comes from the interface.

use serde::Deserialize;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::paint::{Canvas, ERROR, Face, GROUND, LINE, QUIET, TEXT, Tone, fit, width};
use crate::screen::Place;

/// Of a screen that is 600 high.
pub const HEIGHT: f32 = 30.0;
const SIZE: f32 = 14.0;
const GAP: f32 = 16.0;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
    /// What the interface gets to know when somebody touches it.
    pub id: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    /// `accent`, `quiet` or `error`.
    #[serde(default)]
    pub tone: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Bar {
    #[serde(default)]
    pub bottom: bool,
    pub items: Vec<Item>,
}

/// What a touch means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    Space(u32),
    /// The space that is there already, so it is about all of them.
    Spaces,
    Title,
    Item(String),
}

/// Everything there is to see. Nothing is drawn as long as it is the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub bar: Bar,
    pub now: u32,
    pub count: u32,
    pub title: String,
    pub wide: f32,
    pub scale: f32,
    pub accent: Tone,
    /// Something fills the whole screen.
    pub hidden: bool,
}

/// Where something is, from the left to the right.
pub type Spots = Vec<(f32, f32, Spot)>;

impl Bar {
    pub fn place(&self) -> Place {
        let edge = if self.bottom {
            Anchor::Bottom
        } else {
            Anchor::Top
        };
        Place {
            anchor: edge | Anchor::Left | Anchor::Right,
            margin: 0,
            corner: None,
            exclusive: true,
            touch: true,
        }
    }
}

impl Scene {
    pub fn draw(&self) -> (Canvas, Spots) {
        let mut c = Canvas::new(self.wide, HEIGHT, self.scale);
        let mut spots = Spots::new();
        if self.hidden {
            return (c, spots);
        }
        let ground = Tone(GROUND.0, GROUND.1, GROUND.2, 255);
        c.fill(0.0, 0.0, self.wide, HEIGHT, 0.0, ground);
        let line = if self.bar.bottom { 0.0 } else { HEIGHT - 1.0 };
        c.fill(0.0, line, self.wide, 1.0, 0.0, LINE);

        let mut x = 8.0;
        for number in 1..=self.count {
            let here = number == self.now;
            if here {
                c.fill(x, 5.0, 28.0, HEIGHT - 11.0, 5.0, self.accent);
            }
            let tone = if here { ground } else { QUIET };
            c.text_middle(
                Face::Display,
                SIZE,
                x + 14.0,
                19.5,
                tone,
                &number.to_string(),
            );
            let spot = if here {
                Spot::Spaces
            } else {
                Spot::Space(number)
            };
            spots.push((x - 4.0, x + 32.0, spot));
            x += 36.0;
        }
        let left = x + 6.0;

        // From the outside in, the last one is the most important.
        let mut x = self.wide - 12.0;
        for item in self.bar.items.iter().rev() {
            let tone = match item.tone.as_deref() {
                Some("accent") => self.accent,
                Some("error") => ERROR,
                Some("quiet") => QUIET,
                _ => TEXT,
            };
            let end = x;
            if let Some(text) = &item.text {
                x -= width(Face::Display, SIZE, text);
                c.text(Face::Display, SIZE, x, 19.5, tone, text);
            }
            if let Some(icon) = &item.icon {
                x -= if item.text.is_some() { 22.0 } else { 17.0 };
                c.icon(icon, x, 6.0, 17.0, tone);
            }
            spots.push((x - GAP / 2.0, end + GAP / 2.0, Spot::Item(item.id.clone())));
            x -= GAP;
        }
        let room = x - left;
        if room > 60.0 && !self.title.is_empty() {
            let title = fit(Face::Text, SIZE, &self.title, room);
            c.text(Face::Text, SIZE, left, 19.5, QUIET, &title);
        }
        spots.push((left - 6.0, x, Spot::Title));
        (c, spots)
    }
}

pub fn at(spots: &Spots, x: f32) -> Option<Spot> {
    spots
        .iter()
        .find(|(from, to, _)| (*from..*to).contains(&x))
        .map(|(.., spot)| spot.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(items: Vec<Item>, title: &str) -> Scene {
        Scene {
            bar: Bar {
                bottom: false,
                items,
            },
            now: 2,
            count: 3,
            title: title.into(),
            wide: 1024.0,
            scale: 1.0,
            accent: Tone(232, 112, 58, 255),
            hidden: false,
        }
    }

    #[test]
    fn every_place_means_something() {
        let clock = Item {
            id: "clock".into(),
            icon: None,
            text: Some("20:12".into()),
            tone: None,
        };
        let bell = Item {
            id: "bell".into(),
            icon: Some("bell".into()),
            text: Some("2".into()),
            tone: Some("accent".into()),
        };
        let (canvas, spots) = scene(vec![bell, clock], "Notes").draw();
        assert_eq!(canvas.pixels.width(), 1024);
        assert_eq!(at(&spots, 6.0), Some(Spot::Space(1)));
        assert_eq!(at(&spots, 58.0), Some(Spot::Spaces));
        assert_eq!(at(&spots, 94.0), Some(Spot::Space(3)));
        assert_eq!(at(&spots, 300.0), Some(Spot::Title));
        assert_eq!(at(&spots, 1010.0), Some(Spot::Item("clock".into())));
        assert_eq!(at(&spots, 945.0), Some(Spot::Item("bell".into())));
        // The space on the screen is marked.
        let pixel = canvas.pixels.pixel(48, 8).unwrap();
        assert_eq!((pixel.red(), pixel.green()), (232, 112));
    }

    #[test]
    fn a_long_title_ends_before_the_rest() {
        let clock = Item {
            id: "clock".into(),
            icon: None,
            text: Some("20:12".into()),
            tone: None,
        };
        let (_, spots) = scene(vec![clock], &"long ".repeat(100)).draw();
        let (_, end, _) = spots.iter().find(|s| s.2 == Spot::Title).unwrap();
        let (begin, ..) = spots
            .iter()
            .find(|s| s.2 == Spot::Item("clock".into()))
            .unwrap();
        assert!(end <= begin);
    }
}
