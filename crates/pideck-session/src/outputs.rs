//! Screens: the one of the deck and whatever is plugged in, for example a
//! television. Keeps what the user has chosen for each of them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wayland_client::protocol::wl_output::Transform;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols_wlr::output_management::v1::client::{
    zwlr_output_configuration_head_v1::ZwlrOutputConfigurationHeadV1,
    zwlr_output_configuration_v1::{self as configuration, ZwlrOutputConfigurationV1},
    zwlr_output_head_v1::{self as head, ZwlrOutputHeadV1},
    zwlr_output_manager_v1::{self as manager, ZwlrOutputManagerV1},
    zwlr_output_mode_v1::{self as mode, ZwlrOutputModeV1},
};

use crate::input::own_file;
use crate::link::{News, tell};
use crate::screen::State;

/// Width, height and refresh rate in millihertz.
pub type Mode = (i32, i32, i32);

/// What the interface knows about a screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Output {
    pub name: String,
    /// Maker and model, as the screen says.
    pub title: String,
    pub on: bool,
    pub scale: f64,
    /// In degrees.
    pub turn: u32,
    pub mode: Option<Mode>,
    pub modes: Vec<Mode>,
}

/// What the user wants for one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wish {
    pub on: bool,
    pub scale: f64,
    pub turn: u32,
    /// Nothing for the one the screen prefers.
    pub mode: Option<Mode>,
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            on: true,
            scale: 1.0,
            turn: 0,
            mode: None,
        }
    }
}

impl Wish {
    fn sane(&self) -> Self {
        Self {
            scale: if self.scale.is_finite() {
                self.scale.clamp(0.5, 3.0)
            } else {
                1.0
            },
            turn: self.turn / 90 % 4 * 90,
            ..self.clone()
        }
    }
}

#[derive(Default)]
struct Head {
    proxy: Option<ZwlrOutputHeadV1>,
    maker: String,
    model: String,
    modes: Vec<(ZwlrOutputModeV1, Mode)>,
    current: Option<ZwlrOutputModeV1>,
    output: Output,
    /// The stored wish was sent once.
    greeted: bool,
}

#[derive(Default)]
pub struct Outputs {
    pub manager: Option<ZwlrOutputManagerV1>,
    serial: u32,
    heads: Vec<Head>,
    told: Vec<Output>,
}

impl Outputs {
    pub fn scale_of(&self, name: &str) -> Option<f32> {
        let head = self.heads.iter().find(|h| h.output.name == name)?;
        Some(head.output.scale as f32)
    }
}

fn turned(degrees: u32) -> Transform {
    match degrees {
        90 => Transform::_90,
        180 => Transform::_180,
        270 => Transform::_270,
        _ => Transform::Normal,
    }
}

fn degrees(transform: Transform) -> u32 {
    match transform {
        Transform::_90 | Transform::Flipped90 => 90,
        Transform::_180 | Transform::Flipped180 => 180,
        Transform::_270 | Transform::Flipped270 => 270,
        _ => 0,
    }
}

fn wishes() -> BTreeMap<String, Wish> {
    own_file("screens.json")
        .and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn keep(name: &str, wish: &Wish) -> anyhow::Result<()> {
    let file = own_file("screens.json").ok_or_else(|| anyhow::anyhow!("no home directory"))?;
    let mut all = wishes();
    all.insert(name.to_owned(), wish.clone());
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, serde_json::to_string_pretty(&all)?)?;
    Ok(())
}

/// One of the screens has to stay on.
fn leaves_one_on(screens: &[(&str, bool)], name: &str, on: bool) -> bool {
    screens
        .iter()
        .any(|(other, now)| if *other == name { on } else { *now })
}

impl State {
    /// Changes a screen. Only what is kept is there again next time.
    pub fn arrange(&mut self, name: &str, wish: &Wish, keeps: bool) {
        let wish = wish.sane();
        let screens: Vec<(&str, bool)> = self
            .outputs
            .heads
            .iter()
            .map(|h| (h.output.name.as_str(), h.output.on))
            .collect();
        if !leaves_one_on(&screens, name, wish.on) {
            eprintln!("the last screen stays on");
            return;
        }
        if keeps {
            if let Err(e) = keep(name, &wish) {
                eprintln!("the choice for the screen is lost: {e:#}");
            }
        }
        self.apply(&[(name.to_owned(), wish)]);
    }

    fn apply(&self, wishes: &[(String, Wish)]) {
        let Some(manager) = &self.outputs.manager else {
            return;
        };
        let q = &self.q;
        let setup = manager.create_configuration(self.outputs.serial, q, ());
        for one in &self.outputs.heads {
            let Some(proxy) = &one.proxy else { continue };
            let wish = wishes
                .iter()
                .find(|(name, _)| *name == one.output.name)
                .map(|(_, w)| w);
            if !wish.map_or(one.output.on, |w| w.on) {
                setup.disable_head(proxy);
                continue;
            }
            // Without anything else said, everything stays as it is.
            let part = setup.enable_head(proxy, q, ());
            if let Some(wish) = wish {
                part.set_scale(wish.scale);
                part.set_transform(turned(wish.turn));
                let wanted = match wish.mode {
                    Some(m) => one.modes.iter().find(|(_, n)| *n == m),
                    None if !one.output.on => one.modes.first(),
                    None => None,
                };
                if let Some((mode, _)) = wanted {
                    part.set_mode(mode);
                }
            }
        }
        setup.apply();
    }

    /// All news about the screens have arrived.
    fn screens_known(&mut self) {
        for one in &mut self.outputs.heads {
            let find =
                |m: &ZwlrOutputModeV1| one.modes.iter().find(|(p, _)| p == m).map(|(_, m)| *m);
            one.output.mode = one.current.as_ref().and_then(find);
            let mut modes: Vec<Mode> = one.modes.iter().map(|(_, m)| *m).collect();
            modes.sort_by_key(|(w, h, r)| std::cmp::Reverse((w * h, *r)));
            modes.dedup();
            one.output.modes = modes;
            one.output.title = format!("{} {}", one.maker, one.model)
                .replace("Unknown", "")
                .trim()
                .to_owned();
        }
        let now: Vec<Output> = self
            .outputs
            .heads
            .iter()
            .map(|h| h.output.clone())
            .collect();
        if now != self.outputs.told {
            tell(&News::Outputs(now.clone()));
            self.outputs.told = now;
            self.renew_sheets();
        }
        // Unplugged the last one that was on? Then the others come back.
        let mut wanted = Vec::new();
        if !self.outputs.heads.is_empty() && !self.outputs.heads.iter().any(|h| h.output.on) {
            for one in &self.outputs.heads {
                wanted.push((one.output.name.clone(), Wish::default()));
            }
        } else if self.outputs.heads.iter().any(|h| !h.greeted) {
            let stored = wishes();
            let several = self.outputs.heads.len() > 1;
            for one in &mut self.outputs.heads {
                let new = !std::mem::replace(&mut one.greeted, true);
                let Some(wish) = stored.get(&one.output.name) else {
                    continue;
                };
                let o = &one.output;
                #[allow(clippy::float_cmp)]
                let same = o.on == wish.on && o.scale == wish.scale && o.turn == wish.turn;
                // Off only makes sense next to another one.
                if (new || several) && !same && (wish.on || several) {
                    wanted.push((o.name.clone(), wish.sane()));
                }
            }
        }
        let screens: Vec<(&str, bool)> = self
            .outputs
            .heads
            .iter()
            .map(|h| (h.output.name.as_str(), h.output.on))
            .collect();
        let anything = screens.iter().any(|(name, on)| {
            wanted
                .iter()
                .find(|(n, _)| n == name)
                .map_or(*on, |(_, w)| w.on)
        });
        if !wanted.is_empty() && anything {
            self.apply(&wanted);
        }
    }

    fn head(&mut self, proxy: &ZwlrOutputHeadV1) -> Option<&mut Head> {
        self.outputs
            .heads
            .iter_mut()
            .find(|h| h.proxy.as_ref() == Some(proxy))
    }
}

impl Dispatch<ZwlrOutputManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrOutputManagerV1,
        event: manager::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            manager::Event::Head { head } => {
                let output = Output {
                    scale: 1.0,
                    ..Output::default()
                };
                state.outputs.heads.push(Head {
                    proxy: Some(head),
                    output,
                    ..Head::default()
                });
            }
            manager::Event::Done { serial } => {
                state.outputs.serial = serial;
                state.screens_known();
            }
            _ => {}
        }
    }

    event_created_child!(State, ZwlrOutputManagerV1, [
        manager::EVT_HEAD_OPCODE => (ZwlrOutputHeadV1, ()),
    ]);
}

impl Dispatch<ZwlrOutputHeadV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ZwlrOutputHeadV1,
        event: head::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, head::Event::Finished) {
            state
                .outputs
                .heads
                .retain(|h| h.proxy.as_ref() != Some(proxy));
            if proxy.version() >= 3 {
                proxy.release();
            }
            return;
        }
        let Some(one) = state.head(proxy) else { return };
        match event {
            head::Event::Name { name } => one.output.name = name,
            head::Event::Make { make } => one.maker = make,
            head::Event::Model { model } => one.model = model,
            head::Event::Mode { mode } => one.modes.push((mode, (0, 0, 0))),
            head::Event::Enabled { enabled } => {
                one.output.on = enabled != 0;
                if enabled == 0 {
                    one.current = None;
                }
            }
            head::Event::CurrentMode { mode } => one.current = Some(mode),
            head::Event::Transform {
                transform: WEnum::Value(transform),
            } => one.output.turn = degrees(transform),
            head::Event::Scale { scale } => one.output.scale = scale,
            _ => {}
        }
    }

    event_created_child!(State, ZwlrOutputHeadV1, [
        head::EVT_MODE_OPCODE => (ZwlrOutputModeV1, ()),
    ]);
}

impl Dispatch<ZwlrOutputModeV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ZwlrOutputModeV1,
        event: mode::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        for one in &mut state.outputs.heads {
            if matches!(event, mode::Event::Finished) {
                one.modes.retain(|(p, _)| p != proxy);
            } else if let Some((_, known)) = one.modes.iter_mut().find(|(p, _)| p == proxy) {
                match event {
                    mode::Event::Size { width, height } => (known.0, known.1) = (width, height),
                    mode::Event::Refresh { refresh } => known.2 = refresh,
                    _ => {}
                }
            }
        }
        if matches!(event, mode::Event::Finished) && proxy.version() >= 3 {
            proxy.release();
        }
    }
}

impl Dispatch<ZwlrOutputConfigurationV1, ()> for State {
    fn event(
        _: &mut Self,
        setup: &ZwlrOutputConfigurationV1,
        event: configuration::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if !matches!(event, configuration::Event::Succeeded) {
            eprintln!("the screen did not accept the change");
            tell(&News::Refused);
        }
        setup.destroy();
    }
}

impl Dispatch<ZwlrOutputConfigurationHeadV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrOutputConfigurationHeadV1,
        _: <ZwlrOutputConfigurationHeadV1 as Proxy>::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_screen_always_stays_on() {
        let both = [("deck", true), ("tv", true)];
        assert!(leaves_one_on(&both, "deck", false));
        assert!(!leaves_one_on(&[("deck", true)], "deck", false));
        assert!(!leaves_one_on(
            &[("deck", true), ("tv", false)],
            "deck",
            false
        ));
        assert!(leaves_one_on(
            &[("deck", false), ("tv", true)],
            "deck",
            true
        ));
    }

    #[test]
    fn wishes_make_sense() {
        let wish: Wish = serde_json::from_str(r#"{"scale":90,"turn":200}"#).unwrap();
        let sane = wish.sane();
        assert!(sane.on);
        assert!((sane.scale - 3.0).abs() < f64::EPSILON);
        assert_eq!(sane.turn, 180);
        let wish: Wish =
            serde_json::from_str(r#"{"on":true,"scale":0.8,"turn":0,"mode":[1920,1080,60000]}"#)
                .unwrap();
        assert_eq!(wish.mode, Some((1920, 1080, 60000)));
    }

    #[test]
    fn turning_there_and_back() {
        for d in [0, 90, 180, 270] {
            assert_eq!(degrees(turned(d)), d);
        }
    }
}
