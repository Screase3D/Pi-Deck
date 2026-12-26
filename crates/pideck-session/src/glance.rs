//! Small pictures of the windows, so that the list of open programs shows
//! what is in them. The compositor only copies whole screens, and programs
//! fill the screen here. So the picture of a window is taken at the last
//! moment it is in front: right before the interface comes back.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_shm::Format;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self as frame, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

use crate::link::{News, tell};
use crate::screen::State;

/// The user must not notice that something else comes first.
const PATIENCE: Duration = Duration::from_millis(120);
/// About as wide as the cards of the interface.
const WIDTH: u32 = 480;

/// What the user sees next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// The interface.
    Home,
    Window(u32),
    Space(u32),
}

struct Pending {
    window: u32,
    next: After,
    frame: ZwlrScreencopyFrameV1,
    until: Instant,
    shape: Option<Shape>,
    memory: Option<File>,
    upside_down: bool,
    /// Lines at the upper and lower end that belong to the bar.
    bar: (u32, u32),
}

#[derive(Clone, Copy, Debug)]
struct Shape {
    format: Format,
    width: u32,
    height: u32,
    stride: u32,
}

#[derive(Default)]
pub struct Glance {
    manager: Option<ZwlrScreencopyManagerV1>,
    pending: Option<Pending>,
    count: u32,
}

impl Glance {
    /// Without a manager there are no pictures, and nothing waits for them.
    pub fn new(manager: Option<ZwlrScreencopyManagerV1>) -> Self {
        Self {
            manager,
            ..Self::default()
        }
    }

    pub fn next(&self) -> Option<Instant> {
        self.pending.as_ref().map(|p| p.until)
    }

    fn drop_pending(&mut self) -> Option<Pending> {
        let pending = self.pending.take()?;
        pending.frame.destroy();
        Some(pending)
    }
}

/// Only this user can look into it, and it is gone after logging out.
fn directory() -> Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("no runtime directory")?;
    let dir = PathBuf::from(runtime).join("pideck").join("windows");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Removes pictures of this window, or of all.
pub fn forget(window: Option<u32>) {
    let Ok(dir) = directory() else { return };
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let of = name
            .to_str()
            .and_then(|n| n.split('-').next()?.parse().ok());
        if window.is_none() || of == window {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Every block of pixels becomes one, as red, green and blue.
fn shrink(bytes: &[u8], shape: Shape, upside_down: bool) -> Option<(u32, u32, Vec<u8>)> {
    let (red, blue) = match shape.format {
        Format::Xrgb8888 | Format::Argb8888 => (2, 0),
        Format::Xbgr8888 | Format::Abgr8888 => (0, 2),
        _ => return None,
    };
    let step = (shape.width / WIDTH).max(1);
    let (w, h) = (shape.width / step, shape.height / step);
    let mut out = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        let y = if upside_down { h - 1 - y } else { y };
        for x in 0..w {
            let mut sum = [0_u32; 3];
            for dy in 0..step {
                let row = ((y * step + dy) * shape.stride) as usize;
                for dx in 0..step {
                    let at = row + ((x * step + dx) * 4) as usize;
                    let pixel = bytes.get(at..at + 4)?;
                    sum[0] += u32::from(pixel[red]);
                    sum[1] += u32::from(pixel[1]);
                    sum[2] += u32::from(pixel[blue]);
                }
            }
            out.extend(sum.map(|s| (s / (step * step)) as u8));
        }
    }
    Some((w, h, out))
}

/// One side of a picture that is `w` wide, if the left one has `share` percent
/// of it. Also tells how wide that is.
fn side(w: u32, pixels: &[u8], share: u32, right: bool) -> (u32, Vec<u8>) {
    let left = w * share / 100;
    let (from, to) = if right { (left, w) } else { (0, left) };
    let line = |line: &[u8]| line[from as usize * 3..to as usize * 3].to_vec();
    let pixels = pixels.chunks_exact(w as usize * 3).flat_map(line).collect();
    (to - from, pixels)
}

/// Without the bar. Its lines are counted in the picture of the screen.
fn cut(w: u32, h: u32, pixels: Vec<u8>, whole: u32, bar: (u32, u32)) -> (u32, Vec<u8>) {
    let lines = |n: u32| (n * h).div_ceil(whole.max(1));
    let (top, end) = (lines(bar.0), h - lines(bar.1).min(h));
    if (top, end) == (0, h) || top >= end {
        return (h, pixels);
    }
    let line = w as usize * 3;
    let part = pixels[top as usize * line..end as usize * line].to_vec();
    (end - top, part)
}

fn save(path: &Path, w: u32, h: u32, pixels: &[u8]) -> Result<()> {
    let mut text = format!("P6\n{w} {h}\n255\n").into_bytes();
    text.extend_from_slice(pixels);
    std::fs::write(path, text)?;
    Ok(())
}

impl State {
    /// To the interface, after a last look at what was in front.
    pub fn home(&mut self) {
        self.leave_for(After::Home);
    }

    /// The same for everything else that may come next.
    pub fn leave_for(&mut self, next: After) {
        // Somebody is quick: the picture is on its way already, but where it
        // goes after that is what was asked last.
        if let Some(pending) = &mut self.glance.pending {
            pending.next = next;
            return;
        }
        if !self.look_back(next) {
            self.go_on(next);
        }
    }

    fn go_on(&mut self, next: After) {
        match next {
            After::Home => self.go_home(),
            After::Window(window) => self.activate(window),
            After::Space(space) => self.enter(space, None),
        }
    }

    /// Asks for a picture of the window in front. `false` if there is nothing
    /// to wait for.
    fn look_back(&mut self, next: After) -> bool {
        let Some(window) = self.window_in_front() else {
            return false;
        };
        // The picture would show what lies behind it.
        if self.is_small(window) {
            return false;
        }
        let (Some(manager), Some(output)) = (&self.glance.manager, self.upright_output()) else {
            return false;
        };
        let frame = manager.capture_output(0, output, &self.q, ());
        self.glance.pending = Some(Pending {
            window,
            next,
            frame,
            until: Instant::now() + PATIENCE,
            shape: None,
            memory: None,
            upside_down: false,
            bar: self.bar_room(),
        });
        true
    }

    pub fn glance_tick(&mut self, now: Instant) {
        if self.glance.next().is_some_and(|until| until <= now) {
            self.missed();
        }
    }

    fn copy(&mut self) -> Result<()> {
        let pending = self.glance.pending.as_mut().context("nothing is asked")?;
        let shape = pending.shape.context("no size")?;
        let size = u64::from(shape.stride) * u64::from(shape.height);
        ensure!((1..=256_000_000).contains(&size), "a strange size");
        let memory = File::from(memfd_create("pideck-glance", MemfdFlags::CLOEXEC)?);
        memory.set_len(size)?;
        let buffer = self.shared_buffer(
            &memory,
            shape.width,
            shape.height,
            shape.stride,
            shape.format,
        );
        let pending = self.glance.pending.as_mut().context("nothing is asked")?;
        pending.frame.copy(&buffer);
        pending.memory = Some(memory);
        Ok(())
    }

    fn arrived(&mut self) {
        let Some(pending) = self.glance.drop_pending() else {
            return;
        };
        // Both that share the screen are in the picture, a part for each.
        let pair = self.spaces.pair_of(pending.window);
        self.go_on(pending.next);
        let (Some(shape), Some(memory)) = (pending.shape, pending.memory) else {
            return;
        };
        self.glance.count += 1;
        let count = self.glance.count;
        let share = pair.map_or(50, |p| p.share);
        let windows = match pair {
            Some(pair) => vec![(pair.left, Some(false)), (pair.right, Some(true))],
            None => vec![(pending.window, None)],
        };
        // The interface comes up meanwhile.
        std::thread::spawn(move || {
            let mut bytes = vec![0; (shape.stride * shape.height) as usize];
            let result = memory
                .read_exact_at(&mut bytes, 0)
                .context("no picture")
                .and_then(|()| {
                    let (w, h, pixels) =
                        shrink(&bytes, shape, pending.upside_down).context("unknown colours")?;
                    let (h, pixels) = cut(w, h, pixels, shape.height, pending.bar);
                    for (id, right) in windows {
                        forget(Some(id));
                        let path = directory()?.join(format!("{id}-{count}.ppm"));
                        match right {
                            Some(right) => {
                                let (part, pixels) = side(w, &pixels, share, right);
                                save(&path, part, h, &pixels)?;
                            }
                            None => save(&path, w, h, &pixels)?,
                        }
                        let path = path.display().to_string();
                        tell(&News::Look { id, path });
                    }
                    Ok(())
                });
            if let Err(e) = result {
                eprintln!("no picture of a window: {e:#}");
            }
        });
    }

    fn missed(&mut self) {
        if let Some(pending) = self.glance.drop_pending() {
            self.go_on(pending.next);
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for State {
    fn event(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        event: frame::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // One that came too late may still say something.
        let Some(pending) = state.glance.pending.as_mut().filter(|p| p.frame == *frame) else {
            return;
        };
        match event {
            frame::Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } => {
                pending.shape = Some(Shape {
                    format,
                    width,
                    height,
                    stride,
                });
                // Older compositors do not say when the list is complete.
                if frame.version() < 3 && state.copy().is_err() {
                    state.missed();
                }
            }
            frame::Event::BufferDone => {
                if state.copy().is_err() {
                    state.missed();
                }
            }
            frame::Event::Flags {
                flags: WEnum::Value(flags),
            } => pending.upside_down = flags.contains(frame::Flags::YInvert),
            frame::Event::Ready { .. } => state.arrived(),
            frame::Event::Failed => state.missed(),
            _ => {}
        }
    }
}

/// Buffers of pictures stay until the picture is read.
pub struct Kept;

impl Dispatch<WlBuffer, Kept> for State {
    fn event(
        _: &mut Self,
        buffer: &WlBuffer,
        _: <WlBuffer as Proxy>::Event,
        _: &Kept,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        buffer.destroy();
    }
}

delegate_noop!(State: ignore ZwlrScreencopyManagerV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_picture_smaller() {
        // Two blocks of 2 × 2 next to each other would need a screen that is
        // twice as wide as a card.
        let (width, height) = (WIDTH * 2, 4);
        let stride = width * 4 + 8;
        let mut bytes = vec![0; (stride * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let at = (y * stride + x * 4) as usize;
                // Blue, green, red. The upper half is red.
                bytes[at..at + 4].copy_from_slice(if y < 2 {
                    &[0, 10, 200, 0]
                } else {
                    &[100, 10, 0, 0]
                });
            }
        }
        let shape = Shape {
            format: Format::Xrgb8888,
            width,
            height,
            stride,
        };
        let (w, h, pixels) = shrink(&bytes, shape, false).unwrap();
        assert_eq!((w, h, pixels.len()), (WIDTH, 2, (WIDTH * 2 * 3) as usize));
        assert_eq!(pixels[..3], [200, 10, 0]);
        assert_eq!(pixels[(WIDTH * 3) as usize..][..3], [0, 10, 100]);
        let (.., turned) = shrink(&bytes, shape, true).unwrap();
        assert_eq!(turned[..3], [0, 10, 100]);
        let shape = Shape {
            format: Format::Xbgr8888,
            ..shape
        };
        assert_eq!(shrink(&bytes, shape, false).unwrap().2[..3], [0, 10, 200]);
        assert!(shrink(&bytes[..100], shape, false).is_none());
    }

    #[test]
    fn leaves_out_the_bar() {
        // One pixel wide, ten lines for a screen with 100.
        let pixels: Vec<u8> = (0..10).flat_map(|n| [n; 3]).collect();
        let (h, part) = cut(1, 10, pixels.clone(), 100, (15, 0));
        assert_eq!((h, part[0]), (8, 2));
        let (h, part) = cut(1, 10, pixels.clone(), 100, (0, 5));
        assert_eq!((h, part[0]), (9, 0));
        assert_eq!(cut(1, 10, pixels.clone(), 100, (0, 0)), (10, pixels));
    }

    #[test]
    fn cuts_a_picture_in_two() {
        // Three pixels wide, two lines.
        let pixels: Vec<u8> = (0..18).collect();
        assert_eq!(side(3, &pixels, 40, false), (1, vec![0, 1, 2, 9, 10, 11]));
        let right = vec![3, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16, 17];
        assert_eq!(side(3, &pixels, 40, true), (2, right));
        assert_eq!(side(2, &pixels[..6], 50, true), (1, vec![3, 4, 5]));
    }
}
