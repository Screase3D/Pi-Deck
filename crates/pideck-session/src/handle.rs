//! The bar at the edge that leads from every program back to the interface.

use std::time::{Duration, Instant};

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::link::{Grip, Height, Side, Way};
use crate::paint::{Canvas, ERROR, Tone};
use crate::screen::Place;

/// So far a finger has to move for a swipe.
const SWIPE: f64 = 36.0;
/// Held for this long, it leads to the program before.
const HOLD: Duration = Duration::from_millis(450);

#[derive(Default)]
pub struct Handle {
    pub grip: Grip,
    /// Something is wrong with the deck.
    pub alarm: bool,
    /// Where a touch has begun.
    begun: Option<f64>,
    /// When it counts as held. Nothing if there is nowhere to go.
    due: Option<Instant>,
}

impl Handle {
    /// `back` tells whether there is another program to go to.
    pub fn press(&mut self, x: f64, back: bool) {
        self.begun = Some(x);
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

    /// Whether this was the swipe that opens the menu.
    pub fn drag(&mut self, x: f64) -> bool {
        let Some(begun) = self.begun else {
            return false;
        };
        let away = match self.grip.side {
            Side::Right => begun - x,
            Side::Left => x - begun,
        };
        let done = self.grip.way == Way::Swipe && away > SWIPE;
        if done {
            self.forget();
        }
        done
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
        handle.press(10.0, true);
        assert!(!handle.drag(-90.0));
        assert!(handle.release());
        handle.grip.way = Way::Swipe;
        handle.press(10.0, true);
        assert_eq!(handle.next(), None, "a hand at the edge");
        assert!(!handle.release(), "a tap alone does nothing");
        handle.press(10.0, true);
        assert!(!handle.drag(40.0));
        assert!(handle.drag(-40.0));
        assert!(!handle.release(), "only once");
    }

    #[test]
    fn holding_leads_to_the_program_before() {
        let mut handle = Handle::default();
        handle.press(10.0, true);
        let due = handle.next().unwrap();
        assert!(!handle.held(Instant::now()));
        assert!(handle.held(due));
        assert!(!handle.release(), "no menu after that");
        assert_eq!(handle.next(), None);
        handle.press(10.0, false);
        assert_eq!(handle.next(), None, "there is no other program");
        assert!(handle.release());
    }
}
