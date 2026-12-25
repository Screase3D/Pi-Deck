//! The connection to the compositor: windows of other programs, everything
//! that lies on top of them, and the power of the screen.

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_compositor::WlCompositor,
    wl_output::{self, WlOutput},
    wl_pointer::{self, WlPointer},
    wl_region::WlRegion,
    wl_registry::{self, WlRegistry},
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
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as toplevel, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1},
};
use wayland_protocols_wlr::gamma_control::v1::client::{
    zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1,
    zwlr_gamma_control_v1::{self as gamma, ZwlrGammaControlV1},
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

use crate::bar::{self, Bar, Scene, Spot, Spots};
use crate::card::{Card, Matrix};
use crate::clips::Clips;
use crate::glance::{self, After, Glance};
use crate::handle::{Handle, Pull};
use crate::keys::{self, Keys};
use crate::levels::{Colours, Level, Values};
use crate::link::{Means, News, Window, tell};
use crate::notices::Notices;
use crate::outputs::Outputs;
use crate::pad::Pad;
use crate::paint::{Canvas, Tone};
use crate::spaces::{Pair, Spaces};

/// The interface itself.
const OWN: &str = "io.github.screase3d.PiDeck";
/// The digit 9, which switches whether a window stays above all others.
const ON_TOP: u32 = 10;
/// Without input for this long, the next one counts as waking up.
const PAUSE: u32 = 400;

/// What lies on top of other programs. There is one of each at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Leads back to the interface.
    Handle,
    Notices,
    /// Volume or brightness after a key.
    Level,
    /// Readings in a corner.
    Values,
    Keys,
    /// One of the buttons for games.
    Pad(u8),
    /// Makes everything darker.
    Shade,
    /// Along the edge, below everything else here.
    Bar,
}

/// Where something lies.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub anchor: Anchor,
    /// Distance to the edges it is anchored to.
    pub margin: i32,
    /// Exactly here instead, from the upper left corner in pixels.
    pub corner: Option<(i32, i32)>,
    /// Other windows make room.
    pub exclusive: bool,
    /// Without it, touches go through.
    pub touch: bool,
}

struct Sheet {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    view: Option<WpViewport>,
    size: (u32, u32),
    ready: bool,
    /// Drawn before the compositor was ready for it.
    waiting: Option<Vec<u8>>,
}

struct Known {
    handle: ZwlrForeignToplevelHandleV1,
    window: Window,
    away: Away,
    /// Nothing else is to be seen, not even the bar.
    full: bool,
}

/// Whether a window was put away because it belongs to another space.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Away {
    No,
    /// The compositor has not answered yet.
    Asked,
    Yes,
    /// Somebody else has brought it back, for example Alt and Tab.
    Back,
}

/// Objects of the compositor we ask things of.
struct Tools {
    compositor: WlCompositor,
    shm: WlShm,
    layers: Option<ZwlrLayerShellV1>,
    seat: WlSeat,
    power: Option<ZwlrOutputPowerManagerV1>,
    idle: Option<ExtIdleNotifierV1>,
    gamma: Option<ZwlrGammaControlManagerV1>,
    keyboards: Option<ZwpVirtualKeyboardManagerV1>,
    views: Option<WpViewporter>,
}

/// A screen that is on. The first one carries everything that lies on top.
struct Monitor {
    id: u32,
    output: WlOutput,
    name: String,
    /// Size in pixels.
    mode: (i32, i32),
    turned: bool,
    /// Neither turned nor upside down.
    upright: bool,
    power: Option<ZwlrOutputPowerV1>,
    /// Colours and how many steps they have, 0 until that is known.
    gamma: Option<(ZwlrGammaControlV1, u32)>,
}

pub struct State {
    tools: Tools,
    pub q: QueueHandle<Self>,
    // Only there to keep their events coming.
    pointer: Option<WlPointer>,
    touch: Option<WlTouch>,
    monitors: Vec<Monitor>,
    pub outputs: Outputs,
    windows: Vec<Known>,
    last: u32,
    told: Option<(Vec<Window>, u32, bool)>,
    sheets: HashMap<Role, Sheet>,
    /// Which sheet the pointer is on, and where.
    under: Option<(Role, f64, f64)>,
    fingers: HashMap<i32, Role>,
    /// Only while the screen is off.
    wake: Option<ExtIdleNotificationV1>,
    rest: Option<ExtIdleNotificationV1>,
    warmth: Option<u32>,
    colours: Colours,
    /// Nothing until the compositor has said something about curves.
    means: Option<Means>,
    /// What the card was told last. It may still have something from before.
    matrix: Option<Option<Matrix>>,
    pub accent: Tone,
    /// What other programs were told last, bright or not and the accent.
    pub dress: Option<(bool, Tone)>,
    pub handle: Handle,
    /// The handle is out of the picture until then.
    hidden: Option<Instant>,
    pub notices: Notices,
    pub level: Option<Level>,
    pub values: Option<Values>,
    bar: Option<Bar>,
    /// What the bar shows, and what is where in it.
    scene: Option<(Scene, Spots)>,
    pub keys: Keys,
    pub pad: Pad,
    pub glance: Glance,
    pub clips: Clips,
    /// Other programs, the last used one first.
    recent: Vec<u32>,
    /// Which windows are on the screen together.
    pub spaces: Spaces,
    /// The window that lies small in a corner, and in which one.
    small: Option<(u32, u32)>,
    /// Whether another program was in front the last time.
    pad_seen: bool,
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
        let tools = Tools {
            compositor: globals.bind(&q, 1..=4, ())?,
            shm: globals.bind(&q, 1..=1, ())?,
            layers: globals.bind(&q, 1..=4, ()).ok(),
            seat: globals.bind(&q, 1..=5, ())?,
            power: globals.bind(&q, 1..=1, ()).ok(),
            idle: globals.bind(&q, 1..=1, ()).ok(),
            gamma: globals.bind(&q, 1..=1, ()).ok(),
            keyboards: globals.bind(&q, 1..=1, ()).ok(),
            views: globals.bind(&q, 1..=1, ()).ok(),
        };
        let mut outputs = Outputs::default();
        outputs.manager = globals.bind(&q, 1..=4, ()).ok();
        glance::forget(None);
        let glance = Glance::new(globals.bind(&q, 1..=3, ()).ok());
        let clips = Clips::new(globals.bind(&q, 1..=2, ()).ok());
        let mut state = State {
            monitors: monitors(&globals, &q),
            tools,
            q,
            pointer: None,
            touch: None,
            outputs,
            windows: Vec::new(),
            last: 0,
            told: None,
            sheets: HashMap::new(),
            under: None,
            fingers: HashMap::new(),
            wake: None,
            rest: None,
            warmth: None,
            colours: Colours::default(),
            means: None,
            matrix: None,
            accent: Tone(232, 112, 58, 255),
            dress: None,
            handle: Handle::default(),
            hidden: None,
            notices: Notices::default(),
            level: None,
            values: None,
            bar: None,
            scene: None,
            keys: Keys::default(),
            pad: Pad::default(),
            glance,
            clips,
            recent: Vec::new(),
            spaces: Spaces::default(),
            small: None,
            pad_seen: false,
        };
        queue.roundtrip(&mut state)?;
        state.watch_clips();
        state.ask_for_curves();
        queue.roundtrip(&mut state)?;
        Ok(Self {
            connection,
            queue,
            state,
        })
    }
}

fn monitors(globals: &GlobalList, q: &QueueHandle<State>) -> Vec<Monitor> {
    globals.contents().with_list(|list| {
        list.iter()
            .filter(|g| g.interface == WlOutput::interface().name)
            .map(|g| Monitor::new(globals.registry(), g.name, g.version, q))
            .collect()
    })
}

impl Monitor {
    fn new(registry: &WlRegistry, id: u32, version: u32, q: &QueueHandle<State>) -> Self {
        Self {
            id,
            output: registry.bind(id, version.min(4), q, ()),
            name: String::new(),
            mode: (1024, 600),
            turned: false,
            upright: true,
            power: None,
            gamma: None,
        }
    }

    fn forget(self) {
        if let Some(power) = self.power {
            power.destroy();
        }
        if let Some((gamma, _)) = self.gamma {
            gamma.destroy();
        }
        if self.output.version() >= 3 {
            self.output.release();
        }
    }
}

// -------------------------------------------------------------- windows

impl State {
    pub fn activate(&mut self, id: u32) {
        if !self.spaces.is_here(id) {
            self.enter(self.spaces.of(id), Some(id));
            return;
        }
        // Moved here while only the interface was to be seen.
        let waits = |k: &Known| k.away != Away::No && self.spaces.is_here(k.window.id);
        if self.windows.iter().any(waits) {
            self.arrange_space(Some(id));
            return;
        }
        // Whoever shares the screen comes along, below the wanted one.
        if let Some(mate) = self.spaces.pair_of(id).and_then(|p| p.mate(id)) {
            self.raise(mate);
        }
        self.raise(id);
    }

    fn raise(&mut self, id: u32) {
        if let Some(known) = self.windows.iter_mut().find(|k| k.window.id == id) {
            known.away = Away::No;
            known.handle.unset_minimized();
            known.handle.activate(&self.tools.seat);
        }
    }

    pub fn close(&self, id: u32) {
        if let Some(known) = self.windows.iter().find(|k| k.window.id == id) {
            known.handle.close();
        }
    }

    pub fn go_home(&mut self) {
        if let Some(own) = self.windows.iter().find(|k| k.window.app == OWN) {
            self.raise(own.window.id);
        }
    }

    fn put_away(&mut self, id: u32) {
        if let Some(known) = self.windows.iter_mut().find(|k| k.window.id == id) {
            if matches!(known.away, Away::No | Away::Back) {
                known.away = Away::Asked;
                known.handle.set_minimized();
            }
        }
    }

    /// Shows the windows of another space, with this one in front, and puts
    /// all others away. Without any it is the interface that is seen.
    pub fn enter(&mut self, space: u32, front: Option<u32>) {
        // The same one again, if the interface covers it.
        if self.spaces.go(space) || self.window_in_front().is_none() {
            self.arrange_space(front);
        }
        self.show_space();
        self.settle();
    }

    fn arrange_space(&mut self, front: Option<u32>) {
        let (mut here, others): (Vec<u32>, Vec<u32>) = self
            .recent
            .iter()
            .copied()
            .filter(|id| !self.is_small(*id))
            .partition(|id| self.spaces.is_here(*id));
        let front = front.or(here.first().copied());
        let mate = front.and_then(|id| self.spaces.pair_of(id)?.mate(id));
        here.retain(|id| Some(*id) != front && Some(*id) != mate);
        // The last one ends up on top. All of them come back, otherwise nothing
        // would be there when the first one is closed.
        for id in here.into_iter().rev().chain(mate).chain(front) {
            self.raise(id);
        }
        if front.is_none() {
            self.go_home();
        }
        // Only now, so that nothing else gets the keyboard in between.
        for id in others {
            self.put_away(id);
        }
    }

    fn show_space(&mut self) {
        self.show_level(Level::spaces(self.spaces.now(), self.spaces.count()));
    }

    /// To the next space or to the one before.
    pub fn step(&mut self, by: i32) {
        match self.spaces.step(by) {
            Some(space) => self.leave_for(After::Space(space)),
            None => self.show_space(),
        }
    }

    pub fn move_window(&mut self, id: u32, space: u32) {
        let moved = self.spaces.put(id, space);
        if moved.is_empty() {
            return;
        }
        let front = self.window_in_front();
        let mut left = false;
        for one in moved {
            if !self.spaces.is_here(one) {
                left |= front == Some(one);
                self.put_away(one);
            } else if front.is_some() {
                self.raise(one);
            }
            // While somebody arranges things in the interface, it waits until
            // the windows are to be seen again.
        }
        if left {
            self.arrange_space(None);
        }
        self.settle();
    }

    /// Moves the window in front to the next space, and goes there too.
    pub fn take_along(&mut self, by: i32) {
        let Some(id) = self.window_in_front() else {
            return self.step(by);
        };
        if let Some(space) = self.spaces.step(by) {
            self.spaces.put(id, space);
            let space = self.spaces.of(id);
            if self.spaces.go(space) {
                self.arrange_space(Some(id));
            }
            self.settle();
        }
        self.show_space();
    }

    /// Another program, if one is in front.
    pub fn window_in_front(&self) -> Option<u32> {
        self.windows
            .iter()
            .find(|k| k.window.active && k.window.app != OWN)
            .map(|k| k.window.id)
    }

    /// The program that was used before the one in front.
    fn window_before(&self) -> Option<u32> {
        let front = self.window_in_front()?;
        let mate = self.spaces.pair_of(front).and_then(|p| p.mate(front));
        let other = |id: &&u32| {
            let id = **id;
            id != front && Some(id) != mate && self.spaces.is_here(id) && !self.is_small(id)
        };
        self.recent.iter().find(other).copied()
    }

    /// Two programs next to each other. The compositor knows how, but only
    /// listens to keys, see `packaging/session/rc.xml`.
    pub fn split(&mut self, (left, right): (u32, u32), share: u32, focus: u32) {
        let there = |id| self.windows.iter().any(|k| k.window.id == id);
        if left == right || !there(left) || !there(right) {
            return;
        }
        // The arrows, or the digits from 1 to 4.
        let (share, for_left, for_right) = match share {
            60 => (60, 2, 3),
            40 => (40, 4, 5),
            _ => (50, 105, 106),
        };
        // Both belong to where the user is going to look.
        for one in [left, right] {
            if !self.spaces.is_here(one) {
                self.spaces.put(one, self.spaces.now());
            }
        }
        self.spaces.set_pair(None);
        let mut sides = [(right, for_right), (left, for_left)];
        if focus == right {
            sides.reverse();
        }
        for (window, key) in sides {
            self.raise(window);
            self.press_for_compositor(key);
        }
        self.spaces.set_pair(Some(Pair { left, right, share }));
        self.settle();
    }

    /// The whole screen for one again.
    pub fn fill(&mut self, id: u32) {
        const UP: u32 = 103;
        if self.is_small(id) {
            self.make_large();
            return;
        }
        if let Some(mate) = self.spaces.pair_of(id).and_then(|p| p.mate(id)) {
            self.spaces.set_pair(None);
            self.raise(mate);
            self.press_for_compositor(UP);
        }
        self.raise(id);
        self.press_for_compositor(UP);
    }

    pub fn is_small(&self, id: u32) -> bool {
        self.small.is_some_and(|(small, _)| small == id)
    }

    /// Into a corner, or from there to the next one.
    pub fn make_small(&mut self, id: u32) {
        // The digits from 5 to 8 are the corners, see `rc.xml`.
        const FIRST: u32 = 6;
        const CORNERS: u32 = 4;
        if !self.windows.iter().any(|k| k.window.id == id) {
            return;
        }
        if let Some((small, corner)) = self.small {
            // Alone with the interface it may have been put away.
            if small == id && corner + 1 < CORNERS {
                let below = self.below(id);
                self.raise(id);
                self.press_for_compositor(FIRST + corner + 1);
                self.small = Some((id, corner + 1));
                self.go_back_to(below);
                return;
            }
            self.make_large();
            if small == id {
                return;
            }
        }
        // Whoever has shared the screen gets all of it.
        if let Some(mate) = self.spaces.pair_of(id).and_then(|p| p.mate(id)) {
            self.fill(mate);
        }
        // From now on it is everywhere.
        self.spaces.leave(id);
        self.raise(id);
        self.press_for_compositor(FIRST);
        self.press_for_compositor(ON_TOP);
        self.small = Some((id, 0));
        // Even over the interface, somebody wants to use what lies below.
        let mut others = self.recent.iter().copied().filter(|other| *other != id);
        let below = others.find(|other| self.spaces.is_here(*other));
        self.go_back_to(below);
        self.settle();
    }

    /// What is in front apart from the small window, nothing for the interface.
    fn below(&self, small: u32) -> Option<u32> {
        let home = |k: &Known| k.window.app == OWN && k.window.active;
        if self.windows.iter().any(home) {
            return None;
        }
        let mut others = self.recent.iter().copied().filter(|id| *id != small);
        others.find(|id| self.spaces.is_here(*id))
    }

    /// For questions and menus of the interface, which it would cover.
    pub fn make_room(&mut self, clear: bool) {
        let Some((id, _)) = self.small else {
            return;
        };
        if clear {
            self.put_away(id);
        } else {
            let below = self.below(id);
            self.raise(id);
            self.go_back_to(below);
        }
    }

    /// Nothing is the interface.
    fn go_back_to(&mut self, id: Option<u32>) {
        match id {
            Some(id) => self.activate(id),
            None => self.go_home(),
        }
    }

    fn make_large(&mut self) {
        const UP: u32 = 103;
        let Some((id, _)) = self.small.take() else {
            return;
        };
        self.spaces.come(id);
        self.raise(id);
        self.press_for_compositor(ON_TOP);
        self.press_for_compositor(UP);
        self.settle();
    }

    fn press_for_compositor(&self, code: u32) {
        // Super and Control.
        self.press((1 << 6) | (1 << 2), code);
    }

    pub fn seat(&self) -> &WlSeat {
        &self.tools.seat
    }

    /// Presses a key once. What is held is where every keymap has it: 1 for
    /// Shift, 4 for Control and 64 for Super.
    pub fn press(&self, held: u32, code: u32) {
        let Some(keyboard) = self.virtual_keyboard() else {
            return;
        };
        let mut text = keys::keymap("us", "").into_bytes();
        text.push(0);
        if let Ok(file) = memory("pideck-keymap", &text) {
            keyboard.keymap(1, file.as_fd(), text.len() as u32);
            keyboard.modifiers(held, 0, 0, 0);
            keyboard.key(0, code, 1);
            keyboard.key(1, code, 0);
            keyboard.modifiers(0, 0, 0, 0);
        }
        keyboard.destroy();
    }

    /// The screen that carries everything, unless it is turned.
    pub fn upright_output(&self) -> Option<&WlOutput> {
        self.monitors
            .first()
            .filter(|m| m.upright)
            .map(|m| &m.output)
    }

    /// Memory the compositor may write into.
    pub fn shared_buffer(
        &self,
        file: &File,
        w: u32,
        h: u32,
        stride: u32,
        format: wl_shm::Format,
    ) -> WlBuffer {
        let (w, h, stride) = (w as i32, h as i32, stride as i32);
        let pool = self
            .tools
            .shm
            .create_pool(file.as_fd(), stride * h, &self.q, ());
        let buffer = pool.create_buffer(0, w, h, stride, format, &self.q, glance::Kept);
        pool.destroy();
        buffer
    }

    /// Brings the program to the front that sent a notice.
    pub fn activate_app(&mut self, app: &str) {
        let same = |k: &&Known| {
            let name = k.window.app.rsplit('.').next().unwrap_or_default();
            k.window.app.eq_ignore_ascii_case(app) || name.eq_ignore_ascii_case(app)
        };
        if let Some(known) = self.windows.iter().find(same) {
            self.activate(known.window.id);
        }
    }

    /// Whether another program is in front.
    pub fn covered(&self) -> bool {
        let front = |k: &Known| k.window.app == OWN && k.window.active;
        !self.windows.iter().any(front) && self.windows.iter().any(|k| k.window.app != OWN)
    }

    /// Tells the interface what has changed and shows what belongs on top.
    pub fn settle(&mut self) {
        // Somebody else has chosen a window of another space, so that is where
        // the user wants to be.
        let chosen = |k: &&Known| {
            k.window.active && k.away == Away::Back && !self.spaces.is_here(k.window.id)
        };
        if let Some(id) = self.windows.iter().find(chosen).map(|k| k.window.id) {
            self.enter(self.spaces.of(id), Some(id));
            return;
        }
        for known in &self.windows {
            // Until it has a name it may be one of our own.
            let small = self.small.is_some_and(|(id, _)| id == known.window.id);
            if known.window.app != OWN && !known.window.app.is_empty() && !small {
                self.spaces.come(known.window.id);
            }
        }
        let others: Vec<Window> = self
            .windows
            .iter()
            .filter(|k| k.window.app != OWN)
            .map(|k| Window {
                space: self.spaces.of(k.window.id),
                part: self
                    .spaces
                    .pair_of(k.window.id)
                    .and_then(|p| p.part(k.window.id)),
                small: self.is_small(k.window.id),
                ..k.window.clone()
            })
            .collect();
        let front = self
            .windows
            .iter()
            .any(|k| k.window.app == OWN && k.window.active);
        let there = |id: &u32| others.iter().any(|w| w.id == *id);
        self.recent.retain(there);
        for window in &others {
            if window.active {
                self.recent.retain(|id| *id != window.id);
                self.recent.insert(0, window.id);
            } else if !self.recent.contains(&window.id) {
                self.recent.push(window.id);
            }
        }
        self.show_handle();
        self.show_values();
        self.draw_bar();
        let over = self.covered();
        if self.pad_seen != over {
            self.pad_seen = over;
            self.draw_pad();
        }
        let now = (others, self.spaces.now(), front);
        if self.told.as_ref() != Some(&now) {
            tell(&News::Windows(now.0.clone()));
            tell(&News::Space(now.1));
            tell(&News::Front(now.2));
            self.told = Some(now);
        }
    }
}

// --------------------------------------------------------------- sheets

impl State {
    /// How much larger than 1024 × 600 everything is drawn.
    pub fn scale(&self) -> f32 {
        let (w, h) = self.size();
        (w / 1024.0).min(h / 600.0).max(0.5)
    }

    /// Size of the screen in pixels.
    pub fn size(&self) -> (f32, f32) {
        let Some(first) = self.monitors.first() else {
            return (1024.0, 600.0);
        };
        let (w, h) = (first.mode.0 as f32, first.mode.1 as f32);
        if first.turned { (h, w) } else { (w, h) }
    }

    /// How large the user wants everything on this screen. Sheets are drawn
    /// in pixels, but the compositor counts in these.
    fn zoom(&self) -> f32 {
        self.monitors
            .first()
            .and_then(|m| self.outputs.scale_of(&m.name))
            .unwrap_or(1.0)
    }

    /// Pixels of the design for one step of the pointer.
    fn pace(&self) -> f64 {
        f64::from(self.scale() / self.zoom())
    }

    /// Another screen or another size, everything has to be drawn again.
    pub fn renew_sheets(&mut self) {
        for role in [
            Role::Handle,
            Role::Notices,
            Role::Level,
            Role::Values,
            Role::Keys,
            Role::Bar,
        ] {
            self.take_away(role);
        }
        self.scene = None;
        self.draw_bar();
        self.level = None;
        self.take_away(Role::Shade);
        self.show_shade();
        self.show_handle();
        self.show_values();
        self.show_notices();
        self.draw_keys();
        self.draw_pad();
    }

    pub fn put(&mut self, role: Role, place: Place, canvas: Canvas) {
        let size = (canvas.pixels.width(), canvas.pixels.height());
        let bytes = canvas.into_bytes();
        let zoom = self.zoom();
        let Some(layers) = &self.tools.layers else {
            return;
        };
        let q = &self.q;
        let output = self.monitors.first().map(|m| &m.output);
        let views = self
            .tools
            .views
            .as_ref()
            .filter(|_| (zoom - 1.0).abs() > 0.001);
        let sheet = self.sheets.entry(role).or_insert_with(|| {
            let surface = self.tools.compositor.create_surface(q, ());
            let layer = layers.get_layer_surface(
                &surface,
                output,
                Layer::Overlay,
                "pideck".into(),
                q,
                role,
            );
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            layer.set_anchor(place.anchor);
            if !place.touch {
                let nothing = self.tools.compositor.create_region(q, ());
                surface.set_input_region(Some(&nothing));
                nothing.destroy();
            }
            Sheet {
                view: views.map(|v| v.get_viewport(&surface, q, ())),
                surface,
                layer,
                size: (0, 0),
                ready: false,
                waiting: None,
            }
        });
        if sheet.size == size && sheet.ready {
            attach(&self.tools.shm, q, sheet, &bytes);
            return;
        }
        if sheet.size != size {
            sheet.size = size;
            sheet.ready = false;
            let shown = |n: f32| {
                if sheet.view.is_some() {
                    (n / zoom).round()
                } else {
                    n
                }
            };
            let m = shown(place.margin as f32) as i32;
            let (w, h) = (shown(size.0 as f32) as u32, shown(size.1 as f32) as u32);
            if let Some(view) = &sheet.view {
                view.set_destination(w as i32, h as i32);
            }
            sheet.layer.set_size(w, h);
            match place.corner {
                Some((x, y)) => {
                    sheet
                        .layer
                        .set_margin(shown(y as f32) as i32, 0, 0, shown(x as f32) as i32)
                }
                None => sheet.layer.set_margin(m, m, m, m),
            }
            let zone = match role {
                _ if place.exclusive => h as i32,
                // They make room for the bar and the keyboard.
                Role::Values | Role::Notices | Role::Level => 0,
                _ => -1,
            };
            sheet.layer.set_exclusive_zone(zone);
            sheet.surface.commit();
        }
        sheet.waiting = Some(bytes);
    }

    pub fn take_away(&mut self, role: Role) {
        if let Some(sheet) = self.sheets.remove(&role) {
            if let Some(view) = sheet.view {
                view.destroy();
            }
            sheet.layer.destroy();
            sheet.surface.destroy();
        }
        if self.under.is_some_and(|(r, ..)| r == role) {
            self.under = None;
        }
        self.fingers.retain(|_, r| *r != role);
    }

    fn role_of(&self, surface: &WlSurface) -> Option<Role> {
        self.sheets
            .iter()
            .find(|(_, s)| s.surface == *surface)
            .map(|(role, _)| *role)
    }

    /// `finger` tells touches apart, the mouse is -1.
    fn down(&mut self, role: Role, finger: i32, x: f64, y: f64) {
        let k = self.pace();
        let (x, y) = (x / k, y / k);
        match role {
            Role::Handle => {
                let back = self.window_before().is_some();
                self.handle.press(x, y, back);
                self.draw_handle();
            }
            Role::Keys => self.key_down(finger, x as f32, y as f32),
            Role::Pad(part) => self.pad_touched(part, finger, x, y),
            _ => {}
        }
        // Everything else counts when the finger leaves.
        self.fingers.insert(finger, role);
        self.under = Some((role, x, y));
    }

    fn moved(&mut self, role: Role, finger: i32, x: f64, y: f64) {
        let k = self.pace();
        let (x, y) = (x / k, y / k);
        if let (Role::Pad(part), true) = (role, self.fingers.contains_key(&finger)) {
            self.pad_touched(part, finger, x, y);
            return;
        }
        self.under = Some((role, x, y));
        if role != Role::Handle {
            return;
        }
        match self.handle.drag(x, y) {
            Some(Pull::Menu) => self.touched(),
            Some(Pull::Space(by)) => {
                self.draw_handle();
                self.step(by);
            }
            None => {}
        }
    }

    fn up(&mut self, finger: i32) {
        let Some(role) = self.fingers.remove(&finger) else {
            return;
        };
        match role {
            Role::Handle => {
                let tapped = self.handle.release();
                if self.sheets.contains_key(&Role::Handle) {
                    self.draw_handle();
                }
                if tapped {
                    self.touched();
                }
            }
            Role::Keys => self.key_up(finger),
            Role::Pad(_) => self.pad_released(finger),
            Role::Notices => {
                if let Some((_, x, y)) = self.under {
                    self.touch_notice(x as f32, y as f32);
                }
            }
            Role::Bar => {
                if let Some((_, x, _)) = self.under {
                    self.touch_bar(x as f32);
                }
            }
            _ => {}
        }
    }

    /// The handle was used.
    fn touched(&mut self) {
        tell(&News::Handle);
        self.home();
    }

    fn show_handle(&mut self) {
        let wanted = self.covered() && self.handle.grip.shown && self.hidden.is_none();
        if !wanted {
            self.handle.forget();
            self.take_away(Role::Handle);
        } else if !self.sheets.contains_key(&Role::Handle) {
            self.draw_handle();
        }
    }

    pub fn hide_handle(&mut self, time: Duration) {
        self.hidden = Some(Instant::now() + time);
        self.show_handle();
        self.show_shade();
    }

    fn draw_handle(&mut self) {
        let canvas = self.handle.draw(self.scale(), self.accent);
        self.put(Role::Handle, self.handle.place(), canvas);
    }

    /// Something about the handle has changed.
    pub fn renew_handle(&mut self) {
        self.take_away(Role::Handle);
        self.show_handle();
    }

    pub fn show_level(&mut self, level: Level) {
        let canvas = level.draw(self.scale(), self.accent);
        self.put(Role::Level, Level::PLACE, canvas);
        self.level = Some(level);
    }

    pub fn show_bar(&mut self, bar: Option<Bar>) {
        // Another edge needs another sheet.
        if self.bar.as_ref().map(|b| b.bottom) != bar.as_ref().map(|b| b.bottom) {
            self.take_away(Role::Bar);
            self.scene = None;
        }
        self.bar = bar;
        self.draw_bar();
    }

    /// Pixels the bar takes from the upper and from the lower end.
    pub fn bar_room(&self) -> (u32, u32) {
        let high = (bar::HEIGHT * self.scale()).round() as u32;
        match &self.scene {
            Some((scene, _)) if scene.hidden => (0, 0),
            Some((scene, _)) if scene.bar.bottom => (0, high),
            Some(_) => (high, 0),
            None => (0, 0),
        }
    }

    pub fn draw_bar(&mut self) {
        let Some(bar) = self.bar.clone() else {
            return;
        };
        let front = self.windows.iter().find(|k| k.window.active);
        let title = front.map(|k| k.window.title.clone());
        let hidden = front.is_some_and(|k| k.full);
        let scale = self.scale();
        let scene = Scene {
            now: self.spaces.now(),
            count: self.spaces.count(),
            title: title.unwrap_or_default(),
            wide: self.size().0 / scale,
            scale,
            accent: self.accent,
            hidden,
            bar,
        };
        if self.scene.as_ref().is_some_and(|(old, _)| *old == scene) {
            return;
        }
        let (canvas, spots) = scene.draw();
        self.put(Role::Bar, scene.bar.place(), canvas);
        // It keeps its room, so that nothing moves when it comes back.
        if let Some(sheet) = self.sheets.get(&Role::Bar) {
            let nothing = hidden.then(|| self.tools.compositor.create_region(&self.q, ()));
            sheet.surface.set_input_region(nothing.as_ref());
            if let Some(nothing) = nothing {
                nothing.destroy();
            }
            sheet.surface.commit();
        }
        self.scene = Some((scene, spots));
    }

    fn touch_bar(&mut self, x: f32) {
        let Some(spot) = self.scene.as_ref().and_then(|(_, spots)| bar::at(spots, x)) else {
            return;
        };
        match spot {
            Spot::Space(space) => self.leave_for(After::Space(space)),
            Spot::Spaces => tell(&News::Bar("spaces".into())),
            Spot::Title => tell(&News::Bar("title".into())),
            Spot::Item(id) => tell(&News::Bar(id)),
        }
    }

    pub fn show_values(&mut self) {
        // The interface has its own readings.
        match &self.values {
            Some(values) if self.covered() => {
                let place = values.place();
                let canvas = values.draw(self.scale(), self.accent);
                self.put(Role::Values, place, canvas);
            }
            _ => self.take_away(Role::Values),
        }
    }

    // --------------------------------------------------------------- time

    /// When something has to happen without anybody doing anything.
    pub fn next(&self) -> Option<Instant> {
        let level = self.level.as_ref().map(|l| l.until);
        level
            .into_iter()
            .chain(self.notices.next())
            .chain(self.hidden)
            .chain(self.pad.next())
            .chain(self.glance.next())
            .chain(self.clips.next())
            .chain(self.handle.next())
            .min()
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        if self.level.as_ref().is_some_and(|l| l.until <= now) {
            self.level = None;
            self.take_away(Role::Level);
        }
        if self.hidden.is_some_and(|until| until <= now) {
            self.hidden = None;
            self.show_handle();
            self.show_shade();
        }
        self.pad_tick(now);
        self.glance_tick(now);
        self.clips_tick(now);
        if self.handle.held(now) {
            self.draw_handle();
            if let Some(before) = self.window_before() {
                self.leave_for(After::Window(before));
            }
        }
        if self.notices.expire(now) {
            self.show_notices();
        }
    }

    // ------------------------------------------------------------- screen

    /// Off only works if something can switch it on again.
    pub fn switch_screen(&mut self, on: bool) {
        let tools = &self.tools;
        let (Some(power), Some(idle)) = (&tools.power, &tools.idle) else {
            return;
        };
        for one in &mut self.monitors {
            let control = one
                .power
                .get_or_insert_with(|| power.get_output_power(&one.output, &self.q, ()));
            control.set_mode(if on { Mode::On } else { Mode::Off });
        }
        if let Some(wake) = self.wake.take() {
            wake.destroy();
        }
        if !on {
            self.wake = Some(idle.get_idle_notification(PAUSE, &tools.seat, &self.q, Watch::Wake));
        }
        tell(&News::Asleep(!on));
    }

    /// Tells when nobody has touched anything for so long.
    pub fn rest_after(&mut self, seconds: u32) {
        if let Some(rest) = self.rest.take() {
            rest.destroy();
        }
        if let (Some(idle), 1..=86_400) = (&self.tools.idle, seconds) {
            let watch =
                idle.get_idle_notification(seconds * 1000, &self.tools.seat, &self.q, Watch::Rest);
            self.rest = Some(watch);
        }
    }

    /// Less blue light. Nothing means the colours of the screen itself.
    pub fn set_warmth(&mut self, kelvin: Option<u32>) {
        self.warmth = kelvin;
        self.renew_gamma();
    }

    pub fn set_colours(&mut self, colours: Colours) {
        if colours != self.colours {
            self.colours = colours;
            self.renew_gamma();
            self.show_shade();
        }
    }

    /// Something else than the screen would show by itself.
    fn tinted(&self) -> bool {
        // Curves do nothing about the saturation.
        let plain = Colours {
            saturation: self.colours.saturation,
            ..Colours::default()
        };
        self.warmth.is_some() || self.colours != plain
    }

    /// Whether there are curves shows when somebody wants them.
    fn ask_for_curves(&mut self) {
        match (&self.tools.gamma, self.monitors.first_mut()) {
            (Some(gamma), Some(first)) => {
                let control = gamma.get_gamma_control(&first.output, &self.q, ());
                first.gamma = Some((control, 0));
            }
            _ => self.learn(false),
        }
    }

    fn learn(&mut self, curves: bool) {
        if self.means.is_none() {
            let matrix = Card::borrow().is_ok_and(|card| card.mixes());
            let means = Means { curves, matrix };
            self.means = Some(means);
            tell(&News::Picture(means));
        }
    }

    /// What the curves cannot do, or everything if there are none. The kernel
    /// waits for the next picture each time, so many changes become one.
    pub fn mix(&mut self) {
        let Some(means) = self.means.filter(|m| m.matrix) else {
            return;
        };
        let matrix = self.colours.matrix(self.warmth, !means.curves);
        if self.matrix != Some(matrix) {
            self.matrix = Some(matrix);
            if let Err(e) = Card::borrow().and_then(|card| card.mix(matrix.as_ref())) {
                eprintln!("no other colours: {e:#}");
            }
        }
    }

    /// Without any help of the card, something dark lies on top.
    fn show_shade(&mut self) {
        let none = Means::default();
        let wanted = self.means == Some(none) && self.colours.level < 0.995;
        if !wanted || self.hidden.is_some() {
            self.take_away(Role::Shade);
            return;
        }
        let (w, h) = self.size();
        let mut canvas = Canvas::new(w, h, 1.0);
        let dark = (1.0 - self.colours.level) as f32;
        if let Some(black) = tiny_skia::Color::from_rgba(0.0, 0.0, 0.0, dark) {
            canvas.pixels.fill(black);
        }
        let place = Place {
            anchor: Anchor::all(),
            margin: 0,
            corner: None,
            exclusive: false,
            touch: false,
        };
        self.put(Role::Shade, place, canvas);
    }

    fn renew_gamma(&mut self) {
        let tinted = self.tinted();
        for one in &mut self.monitors {
            if !tinted {
                if let Some((control, _)) = one.gamma.take() {
                    // Brings back what was there before.
                    control.destroy();
                }
            } else if one.gamma.is_none() && self.means.is_none_or(|m| m.curves) {
                if let Some(gamma) = &self.tools.gamma {
                    let control = gamma.get_gamma_control(&one.output, &self.q, ());
                    one.gamma = Some((control, 0));
                }
            }
        }
        self.send_gamma();
    }

    fn send_gamma(&self) {
        if !self.tinted() {
            return;
        }
        for one in &self.monitors {
            let Some((control, size @ 1..)) = &one.gamma else {
                continue;
            };
            let table = self.colours.table(self.warmth, *size as usize);
            match memory("pideck-gamma", &table) {
                Ok(file) => control.set_gamma(file.as_fd()),
                Err(e) => eprintln!("no other colours: {e:#}"),
            }
        }
    }

    pub fn virtual_keyboard(&self) -> Option<ZwpVirtualKeyboardV1> {
        let keyboards = self.tools.keyboards.as_ref()?;
        Some(keyboards.create_virtual_keyboard(&self.tools.seat, &self.q, ()))
    }
}

/// A file that only lives in memory, the way the compositor gets data.
pub fn memory(name: &str, bytes: &[u8]) -> Result<File> {
    use std::io::Seek;
    let mut file = File::from(memfd_create(name, MemfdFlags::CLOEXEC)?);
    file.write_all(bytes)?;
    file.rewind()?;
    Ok(file)
}

fn attach(shm: &WlShm, q: &QueueHandle<State>, sheet: &Sheet, bytes: &[u8]) {
    let (w, h) = (sheet.size.0 as i32, sheet.size.1 as i32);
    let file = match memory("pideck-picture", bytes) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("nothing can be drawn: {e:#}");
            return;
        }
    };
    let pool = shm.create_pool(file.as_fd(), w * h * 4, q, ());
    let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, q, ());
    pool.destroy();
    sheet.surface.attach(Some(&buffer), 0, 0);
    sheet.surface.damage_buffer(0, 0, w, h);
    sheet.surface.commit();
}

// --------------------------------------------------------------- events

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
                    space: 0,
                    part: None,
                    small: false,
                },
                away: Away::No,
                full: false,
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
        _: &QueueHandle<Self>,
    ) {
        let Some(at) = state.windows.iter().position(|k| k.handle == *handle) else {
            return;
        };
        let known = &mut state.windows[at];
        let window = &mut known.window;
        match event {
            toplevel::Event::Title { title } => window.title = title,
            toplevel::Event::AppId { app_id } => window.app = app_id,
            toplevel::Event::State { state } => {
                let has = |wanted: toplevel::State| {
                    state
                        .chunks_exact(4)
                        .filter_map(|b| b.try_into().ok().map(u32::from_ne_bytes))
                        .any(|s| s == wanted as u32)
                };
                window.active = has(toplevel::State::Activated);
                known.full = has(toplevel::State::Fullscreen);
                known.away = match (known.away, has(toplevel::State::Minimized)) {
                    (Away::Asked, true) => Away::Yes,
                    (Away::Yes, false) => Away::Back,
                    (Away::Back, true) => Away::Yes,
                    (other, _) => other,
                };
            }
            // Several changes belong together until here.
            toplevel::Event::Done => state.settle(),
            toplevel::Event::Closed => {
                handle.destroy();
                let gone = state.windows.remove(at).window.id;
                glance::forget(Some(gone));
                state.spaces.leave(gone);
                if state.is_small(gone) {
                    state.small = None;
                }
                state.settle();
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, Role> for State {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: layer_surface::Event,
        role: &Role,
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match event {
            layer_surface::Event::Configure { serial, .. } => {
                layer.ack_configure(serial);
                if let Some(sheet) = state.sheets.get_mut(role).filter(|s| s.layer == *layer) {
                    sheet.ready = true;
                    if let Some(bytes) = sheet.waiting.take() {
                        attach(&state.tools.shm, q, sheet, &bytes);
                    }
                }
            }
            layer_surface::Event::Closed => {
                // The screen is gone. The next change brings it back.
                if state.sheets.get(role).is_some_and(|s| s.layer == *layer) {
                    state.take_away(*role);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for State {
    fn event(
        state: &mut Self,
        output: &WlOutput,
        event: wl_output::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(one) = state.monitors.iter_mut().find(|m| m.output == *output) else {
            return;
        };
        match event {
            wl_output::Event::Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                ..
            } if flags.contains(wl_output::Mode::Current) => one.mode = (width, height),
            wl_output::Event::Name { name } => one.name = name,
            wl_output::Event::Geometry {
                transform: WEnum::Value(transform),
                ..
            } => {
                one.upright = transform == wl_output::Transform::Normal;
                one.turned = matches!(
                    transform,
                    wl_output::Transform::_90
                        | wl_output::Transform::_270
                        | wl_output::Transform::Flipped90
                        | wl_output::Transform::Flipped270
                );
            }
            wl_output::Event::Done => state.keys.stale = true,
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
            // Asking again while there is one would bring every event twice.
            if !can.contains(wl_seat::Capability::Pointer) {
                state.pointer = None;
            } else if state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(q, ()));
            }
            if !can.contains(wl_seat::Capability::Touch) {
                state.touch = None;
            } else if state.touch.is_none() {
                state.touch = Some(seat.get_touch(q, ()));
            }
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
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                if let Some(role) = state.role_of(&surface) {
                    state.moved(role, -1, surface_x, surface_y);
                }
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if let Some((role, ..)) = state.under {
                    state.moved(role, -1, surface_x, surface_y);
                }
            }
            wl_pointer::Event::Leave { .. } => state.under = None,
            wl_pointer::Event::Button {
                state: WEnum::Value(pressed),
                ..
            } => match (pressed, state.under) {
                (wl_pointer::ButtonState::Pressed, Some((role, x, y))) => {
                    let k = state.pace();
                    state.down(role, -1, x * k, y * k);
                }
                _ => state.up(-1),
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
            wl_touch::Event::Down {
                surface, id, x, y, ..
            } => {
                if let Some(role) = state.role_of(&surface) {
                    state.down(role, id, x, y);
                }
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                if let Some(role) = state.fingers.get(&id).copied() {
                    state.moved(role, id, x, y);
                }
            }
            wl_touch::Event::Up { id, .. } => state.up(id),
            wl_touch::Event::Cancel => {
                state.handle.forget();
                for finger in state.fingers.keys().copied().collect::<Vec<_>>() {
                    state.key_up(finger);
                    state.pad_released(finger);
                }
                state.fingers.clear();
            }
            _ => {}
        }
    }
}

/// What somebody waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Watch {
    /// The input that switches the screen on again.
    Wake,
    /// A deck nobody uses.
    Rest,
}

impl Dispatch<ExtIdleNotificationV1, Watch> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        watch: &Watch,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let idle = match event {
            ext_idle_notification_v1::Event::Idled => true,
            ext_idle_notification_v1::Event::Resumed => false,
            _ => return,
        };
        match watch {
            Watch::Rest => tell(&News::Idle(idle)),
            Watch::Wake if !idle => state.switch_screen(true),
            Watch::Wake => {}
        }
    }
}

impl Dispatch<ZwlrGammaControlV1, ()> for State {
    fn event(
        state: &mut Self,
        control: &ZwlrGammaControlV1,
        event: gamma::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            gamma::Event::GammaSize { size } => {
                for one in &mut state.monitors {
                    if let Some((_, known)) = one.gamma.as_mut().filter(|(c, _)| c == control) {
                        *known = size;
                    }
                }
                state.learn(true);
                // Goes away again if nobody wants it.
                state.renew_gamma();
            }
            gamma::Event::Failed => {
                control.destroy();
                for one in &mut state.monitors {
                    if one.gamma.as_ref().is_some_and(|(c, _)| c == control) {
                        one.gamma = None;
                    }
                }
                state.learn(false);
                state.show_shade();
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == WlOutput::interface().name => {
                state
                    .monitors
                    .push(Monitor::new(registry, name, version, q));
                state.set_warmth(state.warmth);
            }
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(at) = state.monitors.iter().position(|m| m.id == name) {
                    state.monitors.remove(at).forget();
                    state.renew_sheets();
                }
            }
            _ => {}
        }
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

delegate_noop!(State: ignore WpViewporter);
delegate_noop!(State: ignore WpViewport);
delegate_noop!(State: ignore ZwlrOutputPowerManagerV1);
delegate_noop!(State: ignore ZwlrOutputPowerV1);
delegate_noop!(State: ignore ZwlrGammaControlManagerV1);
delegate_noop!(State: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(State: ignore ZwpVirtualKeyboardV1);
delegate_noop!(State: ignore ExtIdleNotifierV1);
delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlRegion);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore ZwlrLayerShellV1);
