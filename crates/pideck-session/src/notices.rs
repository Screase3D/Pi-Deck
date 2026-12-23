//! Messages of programs. On a desktop its shell shows them, here we do.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use crate::link::{News, tell};
use crate::paint::{
    Canvas, ERROR, Face, LINE, QUIET, RAISED, SURFACE, TEXT, Tone, fit, tone_of, wrap,
};
use crate::screen::{Place, Role, State};
use crate::server::{Ended, Reply};

/// More would hide what the user is doing.
const MOST: usize = 3;
const WIDTH: f32 = 372.0;
const GAP: f32 = 8.0;
const USUAL: Duration = Duration::from_secs(6);

#[derive(Clone, Debug, Default)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    /// Name of its desktop file, if it says so.
    pub program: String,
    pub title: String,
    pub text: String,
    pub icon: Option<Pixmap>,
    /// Name and label.
    pub actions: Vec<(String, String)>,
    pub critical: bool,
    /// Nothing means as long as usual, zero until the user reacts.
    pub time: Option<Duration>,
}

struct Shown {
    notice: Notice,
    until: Option<Instant>,
    /// Where it was drawn.
    top: f32,
    height: f32,
    /// Left and right of its buttons, with the name of the action.
    buttons: Vec<(f32, f32, String)>,
}

#[derive(Default)]
pub struct Notices {
    shown: Vec<Shown>,
    /// Only important ones come through.
    pub quiet: bool,
    pub reply: Option<Reply>,
}

impl Notices {
    pub fn next(&self) -> Option<Instant> {
        self.shown.iter().filter_map(|s| s.until).min()
    }

    pub fn expire(&mut self, now: Instant) -> bool {
        let (over, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.shown)
            .into_iter()
            .partition(|s| s.until.is_some_and(|u| u <= now));
        self.shown = rest;
        for shown in &over {
            self.closed(shown.notice.id, Ended::Expired);
        }
        !over.is_empty()
    }

    fn closed(&self, id: u32, why: Ended) {
        if let Some(reply) = &self.reply {
            reply.closed(id, why);
        }
    }
}

const HEAD: f32 = 34.0;
const LINE_HEIGHT: f32 = 20.0;
const PAD: f32 = 14.0;
const BUTTONS: f32 = 40.0;
const ICON: f32 = 40.0;

/// Draws one message and says where its buttons are.
fn draw(
    c: &mut Canvas,
    y: f32,
    height: f32,
    notice: &Notice,
    accent: Tone,
) -> Vec<(f32, f32, String)> {
    c.fill(0.0, y, WIDTH, height, 12.0, SURFACE);
    c.frame(
        0.0,
        y,
        WIDTH,
        height,
        12.0,
        if notice.critical { ERROR } else { LINE },
    );
    match &notice.icon {
        Some(icon) => c.picture(icon, PAD, y + PAD, ICON),
        None => {
            c.fill(PAD, y + PAD, ICON, ICON, 9.0, tone_of(&notice.app));
            let short: String = notice.app.chars().take(2).collect();
            c.text_middle(
                Face::Display,
                18.0,
                PAD + ICON / 2.0,
                y + PAD + 27.0,
                TEXT,
                &short,
            );
        }
    }
    let left = PAD + ICON + 12.0;
    let room = WIDTH - left - 40.0;
    c.text(
        Face::Strong,
        15.0,
        left,
        y + 28.0,
        TEXT,
        &fit(Face::Strong, 15.0, &notice.title, room),
    );
    c.icon("close", WIDTH - 32.0, y + 12.0, 20.0, QUIET);
    let lines = body(notice);
    for (i, line) in lines.iter().enumerate() {
        c.text(
            Face::Text,
            14.0,
            left,
            y + HEAD + 14.0 + i as f32 * LINE_HEIGHT,
            QUIET,
            line,
        );
    }
    let mut buttons = Vec::new();
    let mut x = left;
    for (name, label) in buttons_of(notice) {
        let label = fit(Face::Strong, 14.0, label, 110.0);
        let w = crate::paint::width(Face::Strong, 14.0, &label) + 28.0;
        let top = y + height - BUTTONS - 6.0;
        c.fill(x, top, w, 34.0, 7.0, RAISED);
        c.text(Face::Strong, 14.0, x + 14.0, top + 22.0, accent, &label);
        buttons.push((x, x + w, name.clone()));
        x += w + 8.0;
    }
    buttons
}

fn body(notice: &Notice) -> Vec<String> {
    wrap(
        Face::Text,
        14.0,
        &notice.text,
        WIDTH - PAD * 2.0 - ICON - 12.0,
        3,
    )
}

/// The action of the message itself needs no button.
fn buttons_of(notice: &Notice) -> impl Iterator<Item = &(String, String)> {
    notice
        .actions
        .iter()
        .filter(|(name, label)| name != "default" && !label.is_empty())
        .take(2)
}

fn height(notice: &Notice) -> f32 {
    let text = HEAD + 6.0 + body(notice).len() as f32 * LINE_HEIGHT;
    let buttons = if buttons_of(notice).next().is_some() {
        BUTTONS + 6.0
    } else {
        0.0
    };
    text.max(PAD + ICON - 6.0) + 10.0 + buttons
}

impl State {
    pub fn add_notice(&mut self, notice: Notice) {
        tell(&News::Notice {
            id: notice.id,
            app: notice.app.clone(),
            program: notice.program.clone(),
            title: notice.title.clone(),
            text: notice.text.clone(),
            critical: notice.critical,
        });
        if self.notices.quiet && !notice.critical {
            return;
        }
        let until = match notice.time {
            // Important ones wait, but not forever, nobody may be there.
            None if notice.critical => Some(Instant::now() + 3 * USUAL),
            None => Some(Instant::now() + USUAL),
            Some(time) if time.is_zero() => None,
            Some(time) => Some(Instant::now() + time.clamp(USUAL / 2, 10 * USUAL)),
        };
        let shown = Shown {
            notice,
            until,
            top: 0.0,
            height: 0.0,
            buttons: Vec::new(),
        };
        let list = &mut self.notices.shown;
        match list.iter_mut().find(|s| s.notice.id == shown.notice.id) {
            Some(old) => *old = shown,
            None => list.insert(0, shown),
        }
        while self.notices.shown.len() > MOST {
            if let Some(old) = self.notices.shown.pop() {
                self.notices.closed(old.notice.id, Ended::Expired);
            }
        }
        self.show_notices();
    }

    pub fn close_notice(&mut self, id: u32, why: Ended) {
        let before = self.notices.shown.len();
        self.notices.shown.retain(|s| s.notice.id != id);
        if self.notices.shown.len() != before {
            self.notices.closed(id, why);
            self.show_notices();
        }
    }

    /// Takes all of them away, the interface has them in its list.
    pub fn hush(&mut self) {
        for shown in std::mem::take(&mut self.notices.shown) {
            self.notices.closed(shown.notice.id, Ended::Expired);
        }
        self.show_notices();
    }

    pub fn show_notices(&mut self) {
        if self.notices.shown.is_empty() {
            self.take_away(Role::Notices);
            return;
        }
        let list = &mut self.notices.shown;
        let mut y = 0.0;
        for shown in list.iter_mut() {
            shown.top = y;
            shown.height = height(&shown.notice);
            y += shown.height + GAP;
        }
        let (scale, accent) = (self.scale(), self.accent);
        let mut canvas = Canvas::new(WIDTH, y - GAP, scale);
        for shown in &mut self.notices.shown {
            shown.buttons = draw(&mut canvas, shown.top, shown.height, &shown.notice, accent);
        }
        let place = Place {
            anchor: Anchor::Top | Anchor::Right,
            margin: 12,
            corner: None,
            exclusive: false,
            touch: true,
        };
        self.put(Role::Notices, place, canvas);
    }

    pub fn touch_notice(&mut self, x: f32, y: f32) {
        let Some(shown) = self
            .notices
            .shown
            .iter()
            .find(|s| (s.top..s.top + s.height).contains(&y))
        else {
            return;
        };
        let id = shown.notice.id;
        // Generous, the cross is small.
        if x > WIDTH - 48.0 && y < shown.top + 48.0 {
            self.close_notice(id, Ended::Dismissed);
            return;
        }
        let button = shown
            .buttons
            .iter()
            .find(|(from, to, _)| (*from..*to).contains(&x) && y > shown.top + shown.height - 50.0)
            .map(|(.., name)| name.clone());
        let action = button.or_else(|| {
            let has = |(name, _): &&(String, String)| name == "default";
            shown
                .notice
                .actions
                .iter()
                .find(has)
                .map(|(n, _)| n.clone())
        });
        let app = if shown.notice.program.is_empty() {
            shown.notice.app.clone()
        } else {
            shown.notice.program.clone()
        };
        if let (Some(action), Some(reply)) = (&action, &self.notices.reply) {
            reply.chosen(id, action);
        }
        self.activate_app(&app);
        self.close_notice(id, Ended::Dismissed);
    }
}

/// Programs send a little HTML.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.replace("<br/>", "\n").replace("<br>", "\n").chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    // The ampersand last, or it would make new ones.
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(out, |text, (from, to)| text.replace(from, to))
}

/// A picture for a name from the icon theme or a path. Only PNG files, others
/// get the first letters of the program.
pub fn find_icon(name: &str) -> Option<Pixmap> {
    if name.is_empty() {
        return None;
    }
    let path = name.strip_prefix("file://").unwrap_or(name);
    if path.starts_with('/') {
        return load(Path::new(path));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let user = home.map(|h| h.join(".local/share"));
    let system =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    user.into_iter()
        .chain(system.split(':').map(PathBuf::from))
        .chain(["/var/lib/flatpak/exports/share".into()])
        .flat_map(|dir| {
            let sizes = ["64x64", "128x128", "96x96", "48x48", "256x256"];
            let file = format!("apps/{name}.png");
            sizes
                .map(|s| dir.join("icons/hicolor").join(s).join(&file))
                .into_iter()
                .chain([dir.join(format!("pixmaps/{name}.png"))])
        })
        .find_map(|file| load(&file))
}

fn load(path: &Path) -> Option<Pixmap> {
    // Nobody needs an icon of many megabytes.
    let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() < 4_000_000);
    small.then(|| Pixmap::load_png(path).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_the_markup() {
        assert_eq!(
            plain("<b>New</b> mail &amp; more<br/>a &lt;b&gt;"),
            "New mail & more\na <b>"
        );
        assert_eq!(plain("&amp;lt;"), "&lt;");
        assert_eq!(plain("5 > 3"), "5 > 3");
    }

    #[test]
    fn a_message_is_as_high_as_its_text() {
        let short = Notice {
            app: "Mail".into(),
            title: "Hello".into(),
            ..Notice::default()
        };
        let long = Notice {
            text: "word ".repeat(60),
            ..short.clone()
        };
        let asking = Notice {
            actions: vec![
                ("default".into(), String::new()),
                ("reply".into(), "Reply".into()),
            ],
            ..short.clone()
        };
        assert!(height(&short) < height(&long));
        assert!(height(&asking) > height(&short) + 30.0);
        assert_eq!(body(&long).len(), 3);
        let mut canvas = Canvas::new(WIDTH, height(&asking), 1.0);
        let buttons = draw(&mut canvas, 0.0, height(&asking), &asking, TEXT);
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0].2, "reply");
    }
}
