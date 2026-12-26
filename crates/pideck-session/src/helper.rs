//! Waits for the compositor, the interface and other programs at once.

use std::io::{ErrorKind, Read};
use std::os::fd::AsFd;
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::Result;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;

use crate::agent::{self, Desk};
use crate::dress;
use crate::gamepad::Mapper;
use crate::glance::After;
use crate::input;
use crate::levels::{Level, Values};
use crate::link::{News, Order, tell};
use crate::paint::parse_tone;
use crate::power;
use crate::range;
use crate::screen::{Role, Screen, State};
use crate::server::{self, Call, Calls, Ended};

pub fn run() -> Result<()> {
    let desk = Desk::default();
    // Without it, everything that needs a password is refused, but the rest
    // still works.
    let _agent = agent::register(desk.clone())
        .map_err(|e| eprintln!("no passwords: {e:#}"))
        .ok();
    let _power_key = power::keep_the_key()
        .map_err(|e| eprintln!("the power button switches off at once: {e:#}"))
        .ok();
    if let Err(e) = crate::input::renew() {
        eprintln!("the compositor keeps its rules: {e:#}");
    }
    let mut screen = Screen::open()?;
    let mut calls = match server::open() {
        Ok((calls, reply)) => {
            screen.state.notices.reply = Some(reply);
            Some(calls)
        }
        Err(e) => {
            eprintln!("no messages: {e:#}");
            None
        }
    };
    let mapper = Mapper::start()
        .map_err(|e| eprintln!("controllers stay as they are: {e:#}"))
        .ok();
    screen.state.settle();
    tell_range();

    let mut stdin = std::io::stdin();
    let mut text = Vec::new();
    loop {
        screen.queue.dispatch_pending(&mut screen.state)?;
        screen.state.tick();
        screen.state.mix();
        if screen.state.keys.stale {
            screen.state.draw_keys();
        }
        screen.connection.flush()?;
        let Some(guard) = screen.queue.prepare_read() else {
            continue;
        };
        let (from_screen, from_interface, from_others) = {
            let wayland = guard.connection_fd();
            let mut waiting = vec![
                PollFd::new(&wayland, PollFlags::IN),
                PollFd::from_borrowed_fd(stdin.as_fd(), PollFlags::IN),
            ];
            if let Some(calls) = &calls {
                waiting.push(PollFd::new(&calls.bell, PollFlags::IN));
            }
            let time = screen.state.next().map(|then| {
                // A bit later rather than a bit too early.
                let rest =
                    then.saturating_duration_since(Instant::now()) + Duration::from_millis(2);
                Timespec {
                    tv_sec: rest.as_secs() as i64,
                    tv_nsec: rest.subsec_nanos().into(),
                }
            });
            match poll(&mut waiting, time.as_ref()) {
                Err(rustix::io::Errno::INTR) => continue,
                other => other?,
            };
            let ready = |i: usize| waiting.get(i).is_some_and(|w| !w.revents().is_empty());
            (ready(0), ready(1), ready(2))
        };
        if from_screen {
            match guard.read() {
                // Somebody was quicker or the event was not for us.
                Err(WaylandError::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
                other => {
                    other?;
                }
            }
        } else {
            drop(guard);
        }
        if from_others {
            for call in calls.as_mut().map(Calls::take).unwrap_or_default() {
                match call {
                    Call::Notify(notice) => screen.state.add_notice(notice),
                    Call::Close(id) => screen.state.close_notice(id, Ended::Closed),
                }
            }
        }
        if from_interface {
            let mut block = [0; 4096];
            let read = stdin.read(&mut block)?;
            if read == 0 {
                // The interface is gone.
                return Ok(());
            }
            text.extend_from_slice(&block[..read]);
            while let Some(end) = text.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = text.drain(..=end).collect();
                match serde_json::from_slice(&line) {
                    Ok(order) => obey(order, &mut screen, &desk, mapper.as_ref())?,
                    // Not printed, it may be a password.
                    Err(_) => eprintln!("an order was not understood"),
                }
            }
        }
    }
}

fn tell_range() {
    if let Some(now) = range::now() {
        let next = range::wanted();
        tell(&News::Range { now, next });
    }
}

fn obey(order: Order, screen: &mut Screen, desk: &Desk, mapper: Option<&Mapper>) -> Result<()> {
    let state = &mut screen.state;
    match order {
        Order::Activate(id) => state.activate(id),
        Order::Close(id) => state.close(id),
        Order::Split {
            left,
            right,
            share,
            focus,
        } => state.split((left, right), share, focus),
        Order::Fill(id) => state.fill(id),
        Order::Small(id) => state.make_small(id),
        Order::Clear(clear) => state.make_room(clear),
        Order::Go(space) => state.leave_for(After::Space(space)),
        Order::Step(by) => state.step(by),
        Order::Move { window, space } => state.move_window(window, space),
        Order::Take(by) => state.take_along(by),
        Order::Copy(text) => state.copy_text(text),
        Order::CopyPicture(path) => state.copy_picture(&path),
        Order::Paste {
            text,
            window,
            terminal,
            typed,
        } => state.paste_text(text, window, terminal, typed),
        Order::Home => state.home(),
        Order::Handle(grip) => {
            let grip = grip.sane();
            if grip != state.handle.grip {
                state.handle.grip = grip;
                state.renew_handle();
            }
        }
        Order::Screen(on) => state.switch_screen(on),
        Order::Alarm(alarm) => {
            if alarm != state.handle.alarm {
                state.handle.alarm = alarm;
                state.renew_handle();
            }
        }
        Order::Look(look) => {
            state.notices.quiet = look.quiet;
            if let Some(accent) = parse_tone(&look.accent) {
                let dress = look.bright.map(|bright| (bright, accent));
                if dress != state.dress {
                    state.dress = dress;
                    if let Some((bright, accent)) = dress {
                        dress::change(bright, accent);
                    }
                }
                state.accent = accent;
                state.show_values();
                state.draw_keys();
                state.draw_bar();
            }
        }
        Order::Level { icon, value, text } => state.show_level(Level::new(icon, value, text)),
        Order::Values { corner, readings } => {
            let values = (!readings.is_empty()).then_some(Values { corner, readings });
            let moved =
                state.values.as_ref().map(|v| v.corner) != values.as_ref().map(|v| v.corner);
            if moved {
                state.take_away(Role::Values);
            }
            if values != state.values || moved {
                state.values = values;
                state.show_values();
            }
        }
        Order::Keyboard(wanted) => state.show_keys(wanted),
        Order::Bar(bar) => state.show_bar(bar),
        Order::Arrange { name, keep, wish } => state.arrange(&name, &wish, keep),
        Order::Input(input) => match input::change(&input) {
            Ok(false) => {}
            Ok(true) => state.new_layout(),
            Err(e) => eprintln!("keyboard and pointer stay as they are: {e:#}"),
        },
        Order::Pad(layout) => state.show_pad(layout),
        Order::Controller(mapping) => {
            if let Some(mapper) = mapper {
                mapper.set(mapping);
            }
        }
        Order::Warmth(kelvin) => state.set_warmth(kelvin),
        Order::Colours(colours) => state.set_colours(colours.sane()),
        Order::Range(range) => match range::set(range) {
            Ok(()) => tell_range(),
            Err(e) => eprintln!("the levels stay as they are: {e:#}"),
        },
        Order::Hush => state.hush(),
        Order::Rest(seconds) => state.rest_after(seconds),
        Order::Shot(path) => take_picture(state, path),
        Order::Password { id, text } => desk.answer(id, Some(text)),
        Order::Cancel(id) => desk.answer(id, None),
    }
    Ok(())
}

/// Without what we have put on top ourselves for a moment.
fn take_picture(state: &mut State, path: String) {
    state.level = None;
    state.take_away(Role::Level);
    state.hide_handle(Duration::from_secs(1));
    std::thread::spawn(move || {
        // Until the next picture is on the screen.
        std::thread::sleep(Duration::from_millis(120));
        let ok = Command::new("grim")
            .arg(&path)
            .status()
            .is_ok_and(|s| s.success());
        tell(&News::Shot { path, ok });
    });
}
