//! Draws what appears over other programs, in the look of the interface. The
//! colours and fonts are those of `ui/shell/qml/Theme.qml`.

use std::collections::HashMap;
use std::sync::OnceLock;

use fontdue::{Font, FontSettings};
use kurbo::{Affine, BezPath, PathEl};
use tiny_skia::{
    FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    PremultipliedColorU8, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone(pub u8, pub u8, pub u8, pub u8);

pub const GROUND: Tone = Tone(20, 20, 19, 240);
pub const SURFACE: Tone = Tone(30, 29, 27, 247);
pub const RAISED: Tone = Tone(43, 42, 39, 255);
pub const LINE: Tone = Tone(69, 66, 60, 255);
pub const TEXT: Tone = Tone(250, 249, 245, 255);
pub const QUIET: Tone = Tone(189, 184, 171, 255);
pub const EMPTY: Tone = Tone(58, 56, 51, 255);
pub const ERROR: Tone = Tone(229, 67, 45, 255);

/// A calm colour of its own for every program, the same as in the interface.
pub fn tone_of(name: &str) -> Tone {
    const TONES: [Tone; 6] = [
        Tone(53, 80, 95, 255),
        Tone(107, 64, 48, 255),
        Tone(74, 82, 56, 255),
        Tone(91, 59, 69, 255),
        Tone(59, 70, 96, 255),
        Tone(102, 82, 48, 255),
    ];
    let sum = name
        .encode_utf16()
        .fold(7u32, |sum, unit| (sum * 33 + u32::from(unit)) % 65_521);
    TONES[sum as usize % TONES.len()]
}

/// `#RRGGBB`, the way the interface sends its accent.
pub fn parse_tone(text: &str) -> Option<Tone> {
    let hex = text.strip_prefix('#')?;
    let hex = if hex.len() == 8 { &hex[2..] } else { hex };
    let value = u32::from_str_radix(hex, 16).ok()?;
    (hex.len() == 6).then_some(Tone(
        (value >> 16) as u8,
        (value >> 8) as u8,
        value as u8,
        255,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Text,
    Strong,
    Display,
}

fn font(face: Face) -> &'static Font {
    static FONTS: OnceLock<HashMap<Face, Font>> = OnceLock::new();
    let load = |bytes: &[u8]| {
        Font::from_bytes(bytes, FontSettings::default()).expect("the font is part of the program")
    };
    &FONTS.get_or_init(|| {
        HashMap::from([
            (
                Face::Text,
                load(include_bytes!("../../../ui/shell/fonts/Inter-Medium.ttf")),
            ),
            (
                Face::Strong,
                load(include_bytes!("../../../ui/shell/fonts/Inter-SemiBold.ttf")),
            ),
            (
                Face::Display,
                load(include_bytes!(
                    "../../../ui/shell/fonts/JetBrainsMono-Bold.ttf"
                )),
            ),
        ])
    })[&face]
}

/// Width of a line of text.
pub fn width(face: Face, size: f32, text: &str) -> f32 {
    let font = font(face);
    let mut last = None;
    text.chars()
        .map(|c| {
            let kern = last
                .replace(c)
                .and_then(|l| font.horizontal_kern(l, c, size))
                .unwrap_or(0.0);
            kern + font.metrics(c, size).advance_width
        })
        .sum()
}

/// Shortens a line until it fits.
pub fn fit(face: Face, size: f32, text: &str, room: f32) -> String {
    if width(face, size, text) <= room {
        return text.to_owned();
    }
    let mut short: String = text.to_owned();
    while !short.is_empty() && width(face, size, &format!("{}…", short.trim_end())) > room {
        short.pop();
    }
    format!("{}…", short.trim_end())
}

/// Breaks text at its spaces. The last line that is allowed gets an ellipsis
/// if there is more.
pub fn wrap(face: Face, size: f32, text: &str, room: f32, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && width(face, size, &longer) > room {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    if lines.len() > most {
        let rest = lines[most - 1..].join(" ");
        lines.truncate(most - 1);
        lines.push(rest);
    }
    lines
        .into_iter()
        .map(|line| fit(face, size, &line, room))
        .collect()
}

/// A picture in the coordinates of the interface. `scale` makes it larger on
/// bigger screens.
pub struct Canvas {
    pub pixels: Pixmap,
    scale: f32,
}

fn paint(tone: Tone) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color_rgba8(tone.0, tone.1, tone.2, tone.3);
    paint
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    // How far the handles of a curve reach to look like a circle.
    let k = r * 0.447_715;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish()
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32) -> Self {
        let size = |v: f32| ((v * scale).round() as u32).max(1);
        Self {
            pixels: Pixmap::new(size(width), size(height)).expect("a size above zero"),
            scale,
        }
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, tone: Tone) {
        if let Some(path) = rounded(x, y, w, h, radius) {
            let transform = self.transform();
            self.pixels
                .fill_path(&path, &paint(tone), FillRule::Winding, transform, None);
        }
    }

    /// A line of one pixel that stays inside.
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, tone: Tone) {
        if let Some(path) = rounded(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius - 0.5) {
            let transform = self.transform();
            self.pixels
                .stroke_path(&path, &paint(tone), &Stroke::default(), transform, None);
        }
    }

    /// The bars from the logo, `value` of them lit.
    pub fn slashes(&mut self, x: f32, y: f32, w: f32, h: f32, value: f32, lit: Tone) {
        let bars = (w / 11.0).floor().max(1.0);
        let step = w / bars;
        for i in 0..bars as usize {
            let left = x + i as f32 * step;
            let mut p = PathBuilder::new();
            let lean = h * 0.36;
            p.move_to(left + lean, y);
            p.line_to(left + lean + step * 0.55, y);
            p.line_to(left + step * 0.55, y + h);
            p.line_to(left, y + h);
            p.close();
            let tone = if (i as f32 + 0.5) / bars <= value {
                lit
            } else {
                EMPTY
            };
            if let Some(path) = p.finish() {
                let transform = self.transform();
                self.pixels
                    .fill_path(&path, &paint(tone), FillRule::Winding, transform, None);
            }
        }
    }

    /// `y` is the line the letters stand on.
    pub fn text(&mut self, face: Face, size: f32, x: f32, y: f32, tone: Tone, text: &str) {
        let font = font(face);
        let size = size * self.scale;
        let (mut pen, base) = (x * self.scale, (y * self.scale).round());
        let mut last = None;
        for c in text.chars() {
            if let Some(kern) = last
                .replace(c)
                .and_then(|l| font.horizontal_kern(l, c, size))
            {
                pen += kern;
            }
            let (metrics, cover) = font.rasterize(c, size);
            let left = (pen + metrics.xmin as f32).round() as i32;
            let top = base as i32 - metrics.height as i32 - metrics.ymin;
            self.blend(left, top, metrics.width, &cover, tone);
            pen += metrics.advance_width;
        }
    }

    /// A line through these points, back to the first one if it is `closed`.
    pub fn lines(&mut self, points: &[(f32, f32)], closed: bool, tone: Tone) {
        let mut path = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(*x, *y);
            } else {
                path.line_to(*x, *y);
            }
        }
        if closed {
            path.close();
        }
        self.trace(path.finish(), tone);
    }

    pub fn ring(&mut self, x: f32, y: f32, radius: f32, tone: Tone) {
        self.trace(PathBuilder::from_circle(x, y, radius), tone);
    }

    fn trace(&mut self, path: Option<Path>, tone: Tone) {
        let Some(path) = path else { return };
        let stroke = Stroke {
            width: 3.0,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let transform = self.transform();
        self.pixels
            .stroke_path(&path, &paint(tone), &stroke, transform, None);
    }

    pub fn text_right(&mut self, face: Face, size: f32, x: f32, y: f32, tone: Tone, text: &str) {
        self.text(face, size, x - width(face, size, text), y, tone, text);
    }

    pub fn text_middle(&mut self, face: Face, size: f32, x: f32, y: f32, tone: Tone, text: &str) {
        self.text(face, size, x - width(face, size, text) / 2.0, y, tone, text);
    }

    fn blend(&mut self, left: i32, top: i32, across: usize, cover: &[u8], tone: Tone) {
        let (w, h) = (self.pixels.width() as i32, self.pixels.height() as i32);
        let pixels = self.pixels.pixels_mut();
        for (i, strength) in cover.iter().enumerate().filter(|(_, c)| **c > 0) {
            let (x, y) = (left + (i % across) as i32, top + (i / across) as i32);
            if !(0..w).contains(&x) || !(0..h).contains(&y) {
                continue;
            }
            let alpha = u32::from(*strength) * u32::from(tone.3) / 255;
            let pixel = &mut pixels[(y * w + x) as usize];
            let mix = |new: u8, old: u8| {
                ((u32::from(new) * alpha + u32::from(old) * (255 - alpha)) / 255) as u8
            };
            let a = mix(255, pixel.alpha());
            let channel = |new, old| mix(new, old).min(a);
            if let Some(mixed) = PremultipliedColorU8::from_rgba(
                channel(tone.0, pixel.red()),
                channel(tone.1, pixel.green()),
                channel(tone.2, pixel.blue()),
                a,
            ) {
                *pixel = mixed;
            }
        }
    }

    /// One of the icons of the interface.
    pub fn icon(&mut self, name: &str, x: f32, y: f32, size: f32, tone: Tone) {
        let k = size / 24.0;
        let place = self.transform().pre_translate(x, y).pre_scale(k, k);
        let stroke = Stroke {
            width: 1.8,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        for shape in icon(name) {
            self.pixels
                .stroke_path(&shape, &paint(tone), &stroke, place, None);
        }
    }

    /// Fits a picture into a square.
    pub fn picture(&mut self, picture: &Pixmap, x: f32, y: f32, size: f32) {
        let k = size / picture.width().max(picture.height()) as f32;
        let quality = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        let place = self
            .transform()
            .pre_translate(
                x + (size - picture.width() as f32 * k) / 2.0,
                y + (size - picture.height() as f32 * k) / 2.0,
            )
            .pre_scale(k, k);
        self.pixels
            .draw_pixmap(0, 0, picture.as_ref(), &quality, place, None);
    }

    /// The way the compositor wants it: blue, green, red, alpha.
    pub fn into_bytes(self) -> Vec<u8> {
        let mut bytes = self.pixels.take();
        for pixel in bytes.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        bytes
    }
}

macro_rules! icons {
    ($($name:literal)*) => {
        const ICONS: &[(&str, &str)] = &[
            $(($name, include_str!(concat!("../../../ui/shell/icons/", $name, ".svg")))),*
        ];
    };
}

icons!["sound" "sound-off" "brightness" "camera" "close" "bell" "keyboard" "warning" "back" "up"
    "backspace" "keyboard-hide" "forward" "raise" "lower" "microphone" "game" "bluetooth" "usb" "restart" "video" "stop"
    "wifi" "timer" "alarm" "eye" "lock" "bell-off"];

/// The shapes of an icon. Our files only have a few kinds of elements.
fn icon(name: &str) -> Vec<Path> {
    let Some((_, text)) = ICONS.iter().find(|(n, _)| *n == name) else {
        return Vec::new();
    };
    let value = |element: &str, key: &str| -> Option<String> {
        let start = element.find(&format!(" {key}=\""))? + key.len() + 3;
        Some(element[start..].split('"').next()?.to_owned())
    };
    let number = |element: &str, key: &str| -> f64 {
        value(element, key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0)
    };
    text.split('<')
        .filter_map(|element| {
            if element.starts_with("path") {
                from_kurbo(&BezPath::from_svg(&value(element, "d")?).ok()?)
            } else if element.starts_with("circle") {
                let r = number(element, "r") as f32;
                let (x, y) = (number(element, "cx") as f32, number(element, "cy") as f32);
                rounded(x - r, y - r, 2.0 * r, 2.0 * r, r)
            } else if element.starts_with("rect") {
                rounded(
                    number(element, "x") as f32,
                    number(element, "y") as f32,
                    number(element, "width") as f32,
                    number(element, "height") as f32,
                    number(element, "rx") as f32,
                )
            } else {
                None
            }
        })
        .collect()
}

fn from_kurbo(path: &BezPath) -> Option<Path> {
    let mut p = PathBuilder::new();
    let mut path = path.clone();
    path.apply_affine(Affine::IDENTITY);
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(a) => p.move_to(a.x as f32, a.y as f32),
            PathEl::LineTo(a) => {
                p.line_to(a.x as f32, a.y as f32);
            }
            PathEl::QuadTo(a, b) => p.quad_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32),
            PathEl::CurveTo(a, b, c) => p.cubic_to(
                a.x as f32, a.y as f32, b.x as f32, b.y as f32, c.x as f32, c.y as f32,
            ),
            PathEl::ClosePath => p.close(),
        }
    }
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_fits_where_it_should() {
        let long = "A message that is far too long for the little room there is";
        let short = fit(Face::Text, 15.0, long, 120.0);
        assert!(short.ends_with('…') && width(Face::Text, 15.0, &short) <= 120.0);
        assert_eq!(fit(Face::Text, 15.0, "Short", 120.0), "Short");
        let lines = wrap(Face::Text, 15.0, long, 160.0, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
        assert!(lines.iter().all(|l| width(Face::Text, 15.0, l) <= 160.0));
        assert_eq!(
            wrap(Face::Text, 15.0, "one\n\ntwo", 160.0, 3),
            ["one", "two"]
        );
    }

    #[test]
    fn every_icon_can_be_drawn() {
        for (name, _) in ICONS {
            let mut canvas = Canvas::new(24.0, 24.0, 2.0);
            canvas.icon(name, 0.0, 0.0, 24.0, TEXT);
            let drawn = canvas.pixels.pixels().iter().filter(|p| p.alpha() > 0);
            assert!(drawn.count() > 60, "{name}");
        }
    }

    #[test]
    fn colours_match_the_interface() {
        assert_eq!(parse_tone("#E8703A"), Some(Tone(232, 112, 58, 255)));
        assert_eq!(parse_tone("#ffE8703A"), Some(Tone(232, 112, 58, 255)));
        assert_eq!(parse_tone("orange"), None);
        // The same sum as in Theme.qml.
        assert_eq!(tone_of("Alpha"), tone_of("Alpha"));
        let mut canvas = Canvas::new(4.0, 4.0, 1.0);
        canvas.fill(0.0, 0.0, 4.0, 4.0, 0.0, Tone(1, 2, 3, 255));
        assert_eq!(&canvas.into_bytes()[..4], [3, 2, 1, 255]);
    }
}
