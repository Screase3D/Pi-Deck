//! Follows the windows of other programs and draws the handle at the edge that
//! leads back to the interface.

use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;

use anyhow::{Context, Result};
use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_compositor::WlCompositor,
    wl_output::WlOutput,
    wl_pointer::{self, WlPointer},
    wl_registry::WlRegistry,
    wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::WlSurface,
    wl_touch::{self, WlTouch},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as toplevel, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{
        self as layer_surface, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
    },
};
use wayland_protocols_wlr::output_power_management::v1::client::{
    zwlr_output_power_manager_v1::ZwlrOutputPowerManagerV1,
    zwlr_output_power_v1::{Mode, ZwlrOutputPowerV1},
};

use crate::link::{Grip, News, Place, Side, Way, Window, tell};

/// The interface itself.
const OWN: &str = "io.github.screase3d.PiDeck";
/// So far a finger has to move for a swipe.
const SWIPE: f64 = 36.0;
/// Without input for this long, the next one counts as waking up.
const PAUSE: u32 = 400;

struct Known {
    handle: ZwlrForeignToplevelHandleV1,
    window: Window,
}

struct Handle {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    ready: bool,
}

pub struct State {
    compositor: WlCompositor,
    shm: WlShm,
    layers: Option<ZwlrLayerShellV1>,
    seat: WlSeat,
    // Only there to keep their events coming.
    _pointer: Option<WlPointer>,
    _touch: Option<WlTouch>,
    windows: Vec<Known>,
    last: u32,
    told: Option<(Vec<Window>, bool)>,
    handle: Option<Handle>,
    grip: Grip,
    /// Where a touch on the handle has begun.
    begun: Option<f64>,
    pointer_x: f64,
    output: Option<WlOutput>,
    power: Option<ZwlrOutputPowerManagerV1>,
    power_control: Option<ZwlrOutputPowerV1>,
    idle: Option<ExtIdleNotifierV1>,
    /// Only while the screen is off.
    wake: Option<ExtIdleNotificationV1>,
    alarm: bool,
}

pub struct Screen {
    pub connection: Connection,
    pub queue: EventQueue<State>,
    pub state: State,
}

impl Screen {
    pub fn open() -> Result<Self> {
        let connection = Connection::connect_to_env().context("no compositor")?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
        let q = queue.handle();
        let _manager: ZwlrForeignToplevelManagerV1 = globals
            .bind(&q, 1..=3, ())
            .context("the compositor does not tell about windows")?;
        let mut state = State {
            compositor: globals.bind(&q, 1..=4, ())?,
            shm: globals.bind(&q, 1..=1, ())?,
            layers: globals.bind(&q, 1..=4, ()).ok(),
            seat: globals.bind(&q, 1..=5, ())?,
            _pointer: None,
            _touch: None,
            windows: Vec::new(),
            last: 0,
            told: None,
            handle: None,
            grip: Grip::default(),
            begun: None,
            pointer_x: 0.0,
            output: globals.bind(&q, 1..=4, ()).ok(),
            power: globals.bind(&q, 1..=1, ()).ok(),
            power_control: None,
            idle: globals.bind(&q, 1..=1, ()).ok(),
            wake: None,
            alarm: false,
        };
        queue.roundtrip(&mut state)?;
        queue.roundtrip(&mut state)?;
        Ok(Self {
            connection,
            queue,
            state,
        })
    }
}

impl State {
    pub fn activate(&self, id: u32) {
        if let Some(known) = self.windows.iter().find(|k| k.window.id == id) {
            known.handle.unset_minimized();
            known.handle.activate(&self.seat);
        }
    }

    pub fn close(&self, id: u32) {
        if let Some(known) = self.windows.iter().find(|k| k.window.id == id) {
            known.handle.close();
        }
    }

    pub fn home(&self) {
        if let Some(known) = self.windows.iter().find(|k| k.window.app == OWN) {
            self.activate(known.window.id);
        }
    }

    pub fn set_grip(&mut self, grip: Grip, q: &QueueHandle<Self>) {
        let grip = grip.sane();
        if grip != self.grip {
            self.grip = grip;
            self.drop_handle();
            self.settle(q);
        }
    }

    fn drop_handle(&mut self) {
        self.begun = None;
        if let Some(handle) = self.handle.take() {
            handle.layer.destroy();
            handle.surface.destroy();
        }
    }

    /// Off only works if something can switch it on again.
    pub fn switch_screen(&mut self, on: bool, q: &QueueHandle<Self>) {
        let (Some(power), Some(idle), Some(output)) = (&self.power, &self.idle, &self.output)
        else {
            return;
        };
        let control = self
            .power_control
            .get_or_insert_with(|| power.get_output_power(output, q, ()));
        control.set_mode(if on { Mode::On } else { Mode::Off });
        if let Some(wake) = self.wake.take() {
            wake.destroy();
        }
        if !on {
            self.wake = Some(idle.get_idle_notification(PAUSE, &self.seat, q, ()));
        }
    }

    fn touched(&mut self) {
        tell(&News::Handle);
        self.home();
    }

    fn press(&mut self, x: f64) {
        self.begun = Some(x);
    }

    fn drag(&mut self, x: f64) {
        let Some(begun) = self.begun else { return };
        let away = match self.grip.side {
            Side::Right => begun - x,
            Side::Left => x - begun,
        };
        if self.grip.way == Way::Swipe && away > SWIPE {
            self.begun = None;
            self.touched();
        }
    }

    fn release(&mut self) {
        if self.begun.take().is_some() && self.grip.way == Way::Tap {
            self.touched();
        }
    }

    pub fn set_alarm(&mut self, alarm: bool, q: &QueueHandle<Self>) {
        if alarm != self.alarm {
            self.alarm = alarm;
            self.draw(q);
        }
    }

    /// Tells the interface what has changed and shows or hides the handle.
    pub fn settle(&mut self, q: &QueueHandle<Self>) {
        let others: Vec<Window> = self
            .windows
            .iter()
            .filter(|k| k.window.app != OWN)
            .map(|k| k.window.clone())
            .collect();
        let front = self
            .windows
            .iter()
            .any(|k| k.window.app == OWN && k.window.active);
        let covered = !front && !others.is_empty();
        if !covered || !self.grip.shown {
            self.drop_handle();
        } else if self.handle.is_none() {
            self.show_handle(q);
        }
        let now = (others, front);
        if self.told.as_ref() != Some(&now) {
            tell(&News::Windows(now.0.clone()));
            tell(&News::Front(now.1));
            self.told = Some(now);
        }
    }

    fn show_handle(&mut self, q: &QueueHandle<Self>) {
        let Some(layers) = &self.layers else {
            return;
        };
        let surface = self.compositor.create_surface(q, ());
        let layer = layers.get_layer_surface(
            &surface,
            None,
            Layer::Overlay,
            "pideck-handle".into(),
            q,
            (),
        );
        let side = match self.grip.side {
            Side::Left => Anchor::Left,
            Side::Right => Anchor::Right,
        };
        layer.set_size(self.grip.width, self.grip.height);
        layer.set_anchor(match self.grip.place {
            Place::Top => side | Anchor::Top,
            Place::Middle => side,
            Place::Bottom => side | Anchor::Bottom,
        });
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        surface.commit();
        self.handle = Some(Handle {
            surface,
            layer,
            ready: false,
        });
    }

    fn draw(&self, q: &QueueHandle<Self>) {
        let Some(handle) = self.handle.as_ref().filter(|h| h.ready) else {
            return;
        };
        let (width, height) = (self.grip.width, self.grip.height);
        let (w, h) = (width as i32, height as i32);
        match picture(width, height, self.grip.side, self.alarm).map(|file| {
            let pool = self.shm.create_pool(file.as_fd(), w * h * 4, q, ());
            let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, q, ());
            pool.destroy();
            buffer
        }) {
            Ok(buffer) => {
                handle.surface.attach(Some(&buffer), 0, 0);
                handle.surface.damage_buffer(0, 0, w, h);
                handle.surface.commit();
            }
            Err(e) => eprintln!("no handle: {e:#}"),
        }
    }
}

/// A slim rounded bar, half transparent. Red if something is wrong.
fn picture(width: u32, height: u32, side: Side, alarm: bool) -> Result<File> {
    let (r, g, b, strength) = if alarm {
        (229.0, 67.0, 45.0, 0.95)
    } else {
        (250.0, 249.0, 245.0, 0.42)
    };
    let radius = 2.5f32;
    let (x0, x1) = match side {
        Side::Right => (width as f32 - 8.0, width as f32 - 3.0),
        Side::Left => (3.0, 8.0),
    };
    // A long area does not need a long bar.
    let bar = (height as f32 - 36.0).clamp(24.0, 170.0);
    let y0 = (height as f32 - bar) / 2.0;
    let y1 = y0 + bar;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // Distance to the line in the middle of the bar.
            let dx = px - f32::midpoint(x0, x1);
            let dy = (y0 + radius - py).max(py - (y1 - radius)).max(0.0);
            let cover = (radius + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0) * strength;
            // Colours are multiplied with the transparency.
            for channel in [b, g, r, 255.0] {
                pixels.push((channel * cover) as u8);
            }
        }
    }
    let mut file = File::from(memfd_create("pideck-handle", MemfdFlags::CLOEXEC)?);
    file.write_all(&pixels)?;
    Ok(file)
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: manager::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let manager::Event::Toplevel { toplevel } = event {
            state.last += 1;
            state.windows.push(Known {
                handle: toplevel,
                window: Window {
                    id: state.last,
                    app: String::new(),
                    title: String::new(),
                    active: false,
                },
            });
        }
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        manager::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: toplevel::Event,
        (): &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        let Some(at) = state.windows.iter().position(|k| k.handle == *handle) else {
            return;
        };
        let window = &mut state.windows[at].window;
        match event {
            toplevel::Event::Title { title } => window.title = title,
            toplevel::Event::AppId { app_id } => window.app = app_id,
            toplevel::Event::State { state } => {
                window.active = state
                    .chunks_exact(4)
                    .filter_map(|b| b.try_into().ok().map(u32::from_ne_bytes))
                    .any(|s| s == toplevel::State::Activated as u32);
            }
            // Several changes belong together until here.
            toplevel::Event::Done => state.settle(q),
            toplevel::Event::Closed => {
                handle.destroy();
                state.windows.remove(at);
                state.settle(q);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: layer_surface::Event,
        (): &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match event {
            layer_surface::Event::Configure { serial, .. } => {
                layer.ack_configure(serial);
                if let Some(handle) = state.handle.as_mut().filter(|h| h.layer == *layer) {
                    handle.ready = true;
                    state.draw(q);
                }
            }
            layer_surface::Event::Closed => {
                // The screen is gone. The next change brings the handle back.
                state.handle = None;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(can),
        } = event
        {
            state._pointer = can
                .contains(wl_seat::Capability::Pointer)
                .then(|| seat.get_pointer(q, ()));
            state._touch = can
                .contains(wl_seat::Capability::Touch)
                .then(|| seat.get_touch(q, ()));
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { surface_x, .. } => state.pointer_x = surface_x,
            wl_pointer::Event::Motion { surface_x, .. } => {
                state.pointer_x = surface_x;
                state.drag(surface_x);
            }
            wl_pointer::Event::Button {
                state: WEnum::Value(pressed),
                ..
            } => match pressed {
                wl_pointer::ButtonState::Pressed => state.press(state.pointer_x),
                _ => state.release(),
            },
            _ => {}
        }
    }
}

impl Dispatch<WlTouch, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlTouch,
        event: wl_touch::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_touch::Event::Down { x, .. } => state.press(x),
            wl_touch::Event::Motion { x, .. } => state.drag(x),
            wl_touch::Event::Up { .. } => state.release(),
            wl_touch::Event::Cancel => state.begun = None,
            _ => {}
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let ext_idle_notification_v1::Event::Resumed = event {
            state.switch_screen(true, q);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlBuffer, ()> for State {
    fn event(
        _: &mut Self,
        buffer: &WlBuffer,
        _: <WlBuffer as Proxy>::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The only event says that the compositor has read it.
        buffer.destroy();
    }
}

delegate_noop!(State: ignore WlOutput);
delegate_noop!(State: ignore ZwlrOutputPowerManagerV1);
delegate_noop!(State: ignore ZwlrOutputPowerV1);
delegate_noop!(State: ignore ExtIdleNotifierV1);
delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore ZwlrLayerShellV1);

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek};

    #[test]
    fn the_handle_is_a_bar_at_the_edge() {
        for (side, inside, outside) in [(Side::Right, 28, 0), (Side::Left, 5, 33)] {
            let mut file = picture(34, 300, side, false).unwrap();
            file.rewind().unwrap();
            let mut pixels = Vec::new();
            file.read_to_end(&mut pixels).unwrap();
            assert_eq!(pixels.len(), 34 * 300 * 4);
            let alpha = |x: usize, y: usize| pixels[(y * 34 + x) * 4 + 3];
            assert_eq!(alpha(outside, 150), 0);
            assert!(alpha(inside, 150) > 90);
            assert_eq!(alpha(inside, 2), 0);
        }
    }
}
