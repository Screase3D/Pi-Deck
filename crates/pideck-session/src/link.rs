//! What the helper and the interface tell each other, one JSON object per
//! line on standard input and output.

use std::io::Write;

use serde::{Deserialize, Serialize};

use crate::bar::Bar;
use crate::gamepad::Mapping;
use crate::input::Input;
use crate::levels::Colours;
use crate::outputs::{Output, Wish};
use crate::pad::Layout;
use crate::range::Range;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Window {
    pub id: u32,
    /// Usually the name of its desktop file.
    pub app: String,
    pub title: String,
    pub active: bool,
    /// The number of the space it belongs to.
    pub space: u32,
    /// From where to where it reaches, in percent of the width. Missing if it
    /// has the whole screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<(u32, u32)>,
    /// It lies small in a corner, above all others and in every space.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub small: bool,
}

/// Depends on the graphics hardware and the kernel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Means {
    /// Brighter or darker, for each colour on its own.
    pub curves: bool,
    /// Colours mixed with each other.
    pub matrix: bool,
}

/// To the interface.
#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum News {
    /// All windows but those of the interface itself.
    Windows(Vec<Window>),
    /// The space on the screen, see `spaces`.
    Space(u32),
    /// The interface is in front.
    Front(bool),
    /// The user has touched the handle at the edge.
    Handle,
    /// The button in the middle of a controller that has a mapping.
    Guide,
    /// Somebody needs a password.
    Ask {
        id: u32,
        /// Why, in the words of the action.
        message: String,
        user: String,
        /// The last attempt was wrong.
        again: bool,
    },
    /// The question is over.
    Asked { id: u32, ok: bool },
    /// A program has sent a message.
    Notice {
        id: u32,
        app: String,
        program: String,
        title: String,
        text: String,
        critical: bool,
    },
    /// All screens that are plugged in.
    Outputs(Vec<Output>),
    /// Levels on the HDMI cable, only if they can be chosen here.
    Range {
        now: Range,
        /// Something else if it has to wait for the next start.
        next: Range,
    },
    /// What can be done about the colours of everything on the screen.
    Picture(Means),
    /// The last change of a screen did not work.
    Refused,
    /// Whether the keyboard on the screen is there.
    Keyboard(bool),
    /// Something in the bar was touched: `title`, `spaces` or an item.
    Bar(String),
    /// The screen was switched off or on again.
    Asleep(bool),
    /// Nobody has touched anything for as long as `Order::Rest` says, or
    /// somebody has again. Videos that play count as somebody.
    Idle(bool),
    /// A small picture of a window, from the last time it was in front.
    Look { id: u32, path: String },
    /// Somebody has copied this text.
    Clip(String),
    /// A picture of the screen was saved, or not.
    Shot { path: String, ok: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Height {
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    Tap,
    /// Away from the edge, so that a hand at the edge does nothing.
    Swipe,
}

/// The handle that leads back to the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Grip {
    pub shown: bool,
    pub side: Side,
    pub place: Height,
    /// Size of the area that can be touched. The visible bar is smaller.
    pub width: u32,
    pub height: u32,
    pub way: Way,
}

impl Default for Grip {
    fn default() -> Self {
        Self {
            shown: true,
            side: Side::Right,
            place: Height::Middle,
            width: 20,
            height: 150,
            way: Way::Tap,
        }
    }
}

impl Grip {
    /// Never so small that it cannot be hit, never half of the screen.
    pub fn sane(self) -> Self {
        Self {
            width: self.width.clamp(8, 80),
            height: self.height.clamp(60, 2000),
            ..self
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Reading {
    pub text: String,
    /// `accent`, `quiet` or `error`.
    #[serde(default)]
    pub tone: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// How everything that lies on top looks and behaves.
#[derive(Clone, Debug, Deserialize)]
pub struct Look {
    /// `#RRGGBB`.
    pub accent: String,
    /// Messages wait for a better moment.
    #[serde(default)]
    pub quiet: bool,
    /// Other programs follow: dark or bright. Nothing leaves them alone.
    #[serde(default)]
    pub bright: Option<bool>,
}

/// From the interface.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Order {
    Activate(u32),
    Close(u32),
    /// Two windows next to each other.
    Split {
        left: u32,
        right: u32,
        /// Percent of the screen for the left one: 40, 50 or 60.
        #[serde(default = "half")]
        share: u32,
        /// Which of them listens to the keyboard after that. Usually the left.
        #[serde(default)]
        focus: u32,
    },
    /// The whole screen for this window.
    Fill(u32),
    /// Small in a corner, above everything else. Again for the next corner, and
    /// after the last one it is large again.
    Small(u32),
    /// The interface needs all of the screen, the small window has to go for as
    /// long as this is true.
    Clear(bool),
    /// To the space with this number. The first free one is made for it.
    Go(u32),
    /// So many spaces further, or back.
    Step(i32),
    /// Puts a window into another space, and leaves it there.
    Move {
        window: u32,
        space: u32,
    },
    /// Goes along with the window in front.
    Take(i32),
    /// Has it ready for all programs.
    Copy(String),
    /// The same for a picture in a file.
    CopyPicture(String),
    /// Puts it into a window. Terminals want other keys.
    Paste {
        text: String,
        window: u32,
        #[serde(default)]
        terminal: bool,
        /// Not to stay in the clipboard.
        #[serde(default)]
        typed: bool,
    },
    /// Brings the interface to the front.
    Home,
    /// How the handle at the edge looks and reacts.
    Handle(Grip),
    /// Switches the screen on or off. The next input switches it on again.
    Screen(bool),
    /// Seconds without input after which `News::Idle` comes, 0 for never.
    Rest(u32),
    /// Colours the handle, because the deck is hot or gets too little power.
    Alarm(bool),
    Look(Look),
    /// Shows a bar for a moment, for example after a key for the volume.
    Level {
        icon: String,
        value: f32,
        text: String,
    },
    /// Readings that stay on top, none to take them away.
    Values {
        corner: Corner,
        readings: Vec<Reading>,
    },
    /// The bar along the edge, nothing to take it away.
    Bar(Option<Bar>),
    /// The keyboard on the screen.
    Keyboard(bool),
    /// Changes a screen, for good only with `keep`.
    Arrange {
        name: String,
        #[serde(default)]
        keep: bool,
        #[serde(flatten)]
        wish: Wish,
    },
    /// Keyboard and pointer.
    Input(Input),
    /// Buttons for games, nothing to take them away.
    Pad(Option<Layout>),
    /// What real controllers do, nothing to leave them as they are.
    Controller(Option<Mapping>),
    /// Warmer colours, in Kelvin. Nothing for the usual ones.
    Warmth(Option<u32>),
    /// Makes up for what the screen does with colours.
    Colours(Colours),
    /// Levels on the HDMI cable.
    Range(Range),
    /// The user sees the messages in the interface now.
    Hush,
    /// Saves a picture of the screen in this file.
    Shot(String),
    Password {
        id: u32,
        text: String,
    },
    Cancel(u32),
}

fn half() -> u32 {
    50
}

pub fn tell(news: &News) {
    let mut out = std::io::stdout().lock();
    // Without a listener there is nothing left to do, the loop ends as well.
    let _ = serde_json::to_writer(&mut out, news)
        .map_err(std::io::Error::from)
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| out.flush());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_speak_the_same() {
        let window = Window {
            id: 3,
            app: "org.kde.dolphin".into(),
            title: "Home".into(),
            active: true,
            space: 2,
            part: None,
            small: false,
        };
        assert_eq!(
            serde_json::to_string(&News::Windows(vec![window])).unwrap(),
            r#"{"windows":[{"id":3,"app":"org.kde.dolphin","title":"Home","active":true,"space":2}]}"#
        );
        assert_eq!(serde_json::to_string(&News::Handle).unwrap(), r#""handle""#);
        for text in [
            r#"{"activate":3}"#,
            r#""home""#,
            r#"{"password":{"id":1,"text":"x"}}"#,
            r#"{"handle":{"shown":false}}"#,
            r#"{"handle":{"side":"left","place":"top","width":34,"height":300,"way":"swipe"}}"#,
            r#"{"screen":false}"#,
            r#"{"rest":600}"#,
            r#"{"split":{"left":3,"right":5}}"#,
            r#"{"split":{"left":3,"right":5,"share":60,"focus":5}}"#,
            r#"{"fill":3}"#,
            r#"{"small":3}"#,
            r#"{"clear":true}"#,
            r#"{"go":2}"#,
            r#"{"step":-1}"#,
            r#"{"move":{"window":3,"space":2}}"#,
            r#"{"take":1}"#,
            r#"{"copy":"a word"}"#,
            r#"{"paste":{"text":"a word","window":3,"terminal":true}}"#,
            r#"{"paste":{"text":"☂","window":3,"typed":true}}"#,
            r#"{"copy-picture":"/home/deck/Pictures/one.png"}"#,
            r##"{"look":{"accent":"#E8703A","quiet":true}}"##,
            r##"{"look":{"accent":"#E8703A","quiet":true,"bright":false}}"##,
            r#"{"level":{"icon":"sound","value":0.4,"text":"40 %"}}"#,
            r#"{"values":{"corner":"top-left","readings":[{"text":"58 °C"},{"text":"2.4","tone":"accent"}]}}"#,
            r#"{"warmth":null}"#,
            r#"{"warmth":3400}"#,
            r#"{"colours":{"contrast":0.4,"mid":-0.2,"saturation":1.3}}"#,
            r#"{"colours":{}}"#,
            r#"{"range":"limited"}"#,
            r#"{"keyboard":true}"#,
            r#"{"bar":null}"#,
            r#"{"bar":{"bottom":true,"items":[{"id":"wifi","icon":"wifi"},{"id":"clock","text":"20:12","tone":"accent"}]}}"#,
            r#"{"pad":null}"#,
            r#"{"controller":null}"#,
            r#"{"controller":{"left":"pointer","speed":1.5,"buttons":{"south":"mouse-left","guide":"none"}}}"#,
            r#"{"pad":{"parts":[{"kind":"stick","x":120,"y":450}]}}"#,
            r#"{"input":{"layout":"de","speed":0.2}}"#,
            r#"{"arrange":{"name":"HDMI-A-1","keep":true,"on":true,"scale":0.8,"turn":180}}"#,
        ] {
            assert!(serde_json::from_str::<Order>(text).is_ok(), "{text}");
        }
    }
}
