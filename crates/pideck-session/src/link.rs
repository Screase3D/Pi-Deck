//! What the helper and the interface tell each other, one JSON object per
//! line on standard input and output.

use std::io::Write;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Window {
    pub id: u32,
    /// Usually the name of its desktop file.
    pub app: String,
    pub title: String,
    pub active: bool,
}

/// To the interface.
#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum News {
    /// All windows but those of the interface itself.
    Windows(Vec<Window>),
    /// The interface is in front.
    Front(bool),
    /// The user has touched the handle at the edge.
    Handle,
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
}

/// From the interface.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Order {
    Activate(u32),
    Close(u32),
    /// Brings the interface to the front.
    Home,
    /// Whether there may be a handle at the edge.
    Handle(bool),
    /// Colours the handle, because the deck is hot or gets too little power.
    Alarm(bool),
    Password {
        id: u32,
        text: String,
    },
    Cancel(u32),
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
        };
        assert_eq!(
            serde_json::to_string(&News::Windows(vec![window])).unwrap(),
            r#"{"windows":[{"id":3,"app":"org.kde.dolphin","title":"Home","active":true}]}"#
        );
        assert_eq!(serde_json::to_string(&News::Handle).unwrap(), r#""handle""#);
        for text in [
            r#"{"activate":3}"#,
            r#""home""#,
            r#"{"password":{"id":1,"text":"x"}}"#,
        ] {
            assert!(serde_json::from_str::<Order>(text).is_ok(), "{text}");
        }
    }
}
