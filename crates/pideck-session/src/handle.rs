//! The bar at the edge that leads from every program back to the interface.

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::link::{Grip, Height, Side, Way};
use crate::paint::{Canvas, ERROR, Tone};
use crate::screen::Place;

/// So far a finger has to move for a swipe.
const SWIPE: f64 = 36.0;

#[derive(Default)]
pub struct Handle {
    pub grip: Grip,
    /// Something is wrong with the deck.
    pub alarm: bool,
    /// Where a touch has begun.
    begun: Option<f64>,
}

impl Handle {
    pub fn press(&mut self, x: f64) {
        self.begun = Some(x);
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
            self.begun = None;
        }
        done
    }

    /// Whether this was the tap that opens the menu.
    pub fn release(&mut self) -> bool {
        self.begun.take().is_some() && self.grip.way == Way::Tap
    }

    pub fn forget(&mut self) {
        self.begun = None;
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

    pub fn draw(&self, scale: f32) -> Canvas {
        let (width, height) = (self.grip.width as f32, self.grip.height as f32);
        let mut canvas = Canvas::new(width, height, scale);
        // A long area does not need a long bar.
        let bar = (height - 36.0).clamp(24.0, 170.0);
        let x = match self.grip.side {
            Side::Right => width - 8.0,
            Side::Left => 3.0,
        };
        let tone = if self.alarm {
            ERROR
        } else {
            Tone(250, 249, 245, 107)
        };
        canvas.fill(x, (height - bar) / 2.0, 5.0, bar, 2.5, tone);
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
            let canvas = handle.draw(1.0);
            let alpha = |x, y| canvas.pixels.pixel(x, y).unwrap().alpha();
            assert_eq!(alpha(outside, 150), 0);
            assert!(alpha(inside, 150) > 90);
            assert_eq!(alpha(inside, 2), 0);
        }
    }

    #[test]
    fn a_swipe_goes_away_from_the_edge() {
        let mut handle = Handle::default();
        handle.press(10.0);
        assert!(!handle.drag(-90.0));
        assert!(handle.release());
        handle.grip.way = Way::Swipe;
        handle.press(10.0);
        assert!(!handle.release(), "a tap alone does nothing");
        handle.press(10.0);
        assert!(!handle.drag(40.0));
        assert!(handle.drag(-40.0));
        assert!(!handle.release(), "only once");
    }
}
