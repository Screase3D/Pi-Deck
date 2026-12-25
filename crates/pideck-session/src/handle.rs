//! The bar at the edge that leads from every program back to the interface.

use std::time::{Duration, Instant};

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::link::{Grip, Height, Side, Way};
use crate::paint::{Canvas, ERROR, Tone};
use crate::screen::Place;

/// So far a finger has to move for a swipe.
const SWIPE: f64 = 36.0;
/// The same along the edge, where a finger slips more easily.
const ALONG: f64 = 54.0;
/// Held for this long, it leads to the program before.
const HOLD: Duration = Duration::from_millis(450);

/// What a finger wants that moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    Menu,
    /// To the next space, or to the one before.
    Space(i32),
}

#[derive(Default)]
pub struct Handle {
    pub grip: Grip,
    /// Something is wrong with the deck.
    pub alarm: bool,
    /// Where a touch has begun.
    begun: Option<(f64, f64)>,
    /// When it counts as held. Nothing if there is nowhere to go.
    due: Option<Instant>,
}

impl Handle {
    /// `back` tells whether there is another program to go to.
    pub fn press(&mut self, x: f64, y: f64, back: bool) {
        self.begun = Some((x, y));
        // A hand at the edge does nothing, however long it stays there.
        self.due = (back && self.grip.way == Way::Tap).then(|| Instant::now() + HOLD);
    }

    pub fn next(&self) -> Option<Instant> {
        self.due
    }

    /// Whether it was held long enough by now.
    pub fn held(&mut self, now: Instant) -> bool {
        let done = self.due.is_some_and(|due| due <= now);
        if done {
            self.forget();
        }
        done
    }

    /// Away from the edge opens the menu, if that is the way. Up and down lead
    /// to other spaces.
    pub fn drag(&mut self, x: f64, y: f64) -> Option<Pull> {
        let begun = self.begun?;
        let away = match self.grip.side {
            Side::Right => begun.0 - x,
            Side::Left => x - begun.0,
        };
        let up = begun.1 - y;
        let pull = if self.grip.way == Way::Swipe && away > SWIPE {
            Pull::Menu
        } else if up.abs() > ALONG && up.abs() > away.abs() * 1.5 {
            Pull::Space(if up > 0.0 { 1 } else { -1 })
        } else {
            // A finger on its way somewhere is not holding still.
            if up.abs() > ALONG / 3.0 {
                self.due = None;
            }
            return None;
        };
        self.forget();
        Some(pull)
    }

    /// Whether this was the tap that opens the menu.
    pub fn release(&mut self) -> bool {
        self.due = None;
        self.begun.take().is_some() && self.grip.way == Way::Tap
    }

    pub fn forget(&mut self) {
        self.begun = None;
        self.due = None;
    }

    pub fn place(&self) -> Place {
        let side = match self.grip.side {
            Side::Left => Anchor::Left,
            Side::Right => Anchor::Right,
        };
        Place {
            anchor: match self.grip.place {
                Height::Top => side | Anchor::Top,
                Height::Middle => side,
                Height::Bottom => side | Anchor::Bottom,
            },
            margin: 0,
            corner: None,
            exclusive: false,
            touch: true,
        }
    }

    pub fn draw(&self, scale: f32, accent: Tone) -> Canvas {
        let (width, height) = (self.grip.width as f32, self.grip.height as f32);
        let mut canvas = Canvas::new(width, height, scale);
        // A long area does not need a long bar.
        let bar = (height - 36.0).clamp(24.0, 170.0);
        // It answers to the finger.
        let touched = self.begun.is_some();
        let thick = if touched { 8.0 } else { 5.0 };
        let x = match self.grip.side {
            Side::Right => width - 3.0 - thick,
            Side::Left => 3.0,
        };
        let tone = if self.alarm {
            ERROR
        } else if touched {
            accent
        } else {
            Tone(250, 249, 245, 107)
        };
        canvas.fill(x, (height - bar) / 2.0, thick, bar, thick / 2.0, tone);
        canvas
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_a_bar_at_the_edge() {
        for (side, inside, outside) in [(Side::Right, 28, 0), (Side::Left, 5, 33)] {
            let handle = Handle {
                grip: Grip {
                    side,
                    width: 34,
                    height: 300,
                    ..Grip::default()
                },
                ..Handle::default()
            };
            let canvas = handle.draw(1.0, ERROR);
            let alpha = |x, y| canvas.pixels.pixel(x, y).unwrap().alpha();
            assert_eq!(alpha(outside, 150), 0);
            assert!(alpha(inside, 150) > 90);
            assert_eq!(alpha(inside, 2), 0);
        }
    }

    #[test]
    fn a_swipe_goes_away_from_the_edge() {
        let mut handle = Handle::default();
        handle.press(10.0, 50.0, true);
        assert_eq!(handle.drag(-90.0, 50.0), None);
        assert!(handle.release());
        handle.grip.way = Way::Swipe;
        handle.press(10.0, 50.0, true);
        assert_eq!(handle.next(), None, "a hand at the edge");
        assert!(!handle.release(), "a tap alone does nothing");
        handle.press(10.0, 50.0, true);
        assert_eq!(handle.drag(40.0, 50.0), None);
        assert_eq!(handle.drag(-40.0, 60.0), Some(Pull::Menu));
        assert!(!handle.release(), "only once");
    }

    #[test]
    fn up_and_down_lead_to_other_spaces() {
        for way in [Way::Tap, Way::Swipe] {
            let mut handle = Handle::default();
            handle.grip.way = way;
            handle.press(10.0, 100.0, true);
            assert_eq!(handle.drag(8.0, 70.0), None);
            assert_eq!(handle.next(), None, "it is not held any more");
            assert_eq!(handle.drag(4.0, 40.0), Some(Pull::Space(1)));
            assert_eq!(handle.drag(4.0, -40.0), None, "one at a time");
            assert!(!handle.release(), "no menu after that");
            handle.press(10.0, 20.0, true);
            assert_eq!(handle.drag(14.0, 80.0), Some(Pull::Space(-1)));
        }
    }

    #[test]
    fn holding_leads_to_the_program_before() {
        let mut handle = Handle::default();
        handle.press(10.0, 50.0, true);
        let due = handle.next().unwrap();
        assert!(!handle.held(Instant::now()));
        assert!(handle.held(due));
        assert!(!handle.release(), "no menu after that");
        assert_eq!(handle.next(), None);
        handle.press(10.0, 50.0, false);
        assert_eq!(handle.next(), None, "there is no other program");
        assert!(handle.release());
    }
}
