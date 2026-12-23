//! Waits for the compositor and for the interface at the same time.

use std::io::{ErrorKind, Read};
use std::os::fd::AsFd;

use anyhow::Result;
use rustix::event::{PollFd, PollFlags, poll};
use wayland_client::backend::WaylandError;

use crate::agent::{self, Desk};
use crate::link::Order;
use crate::power;
use crate::windows::Screen;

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
    let mut screen = Screen::open()?;
    let q = screen.queue.handle();
    screen.state.settle(&q);

    let mut stdin = std::io::stdin();
    let mut text = Vec::new();
    loop {
        screen.queue.dispatch_pending(&mut screen.state)?;
        screen.connection.flush()?;
        let Some(guard) = screen.queue.prepare_read() else {
            continue;
        };
        let (from_screen, from_interface) = {
            let wayland = guard.connection_fd();
            let mut waiting = [
                PollFd::new(&wayland, PollFlags::IN),
                PollFd::from_borrowed_fd(stdin.as_fd(), PollFlags::IN),
            ];
            match poll(&mut waiting, None) {
                Err(rustix::io::Errno::INTR) => continue,
                other => other?,
            };
            (
                !waiting[0].revents().is_empty(),
                !waiting[1].revents().is_empty(),
            )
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
                    Ok(order) => obey(order, &mut screen, &desk),
                    // Not printed, it may be a password.
                    Err(_) => eprintln!("an order was not understood"),
                }
            }
        }
    }
}

fn obey(order: Order, screen: &mut Screen, desk: &Desk) {
    let q = screen.queue.handle();
    let state = &mut screen.state;
    match order {
        Order::Activate(id) => state.activate(id),
        Order::Close(id) => state.close(id),
        Order::Home => state.home(),
        Order::Handle(grip) => state.set_grip(grip, &q),
        Order::Screen(on) => state.switch_screen(on, &q),
        Order::Alarm(alarm) => state.set_alarm(alarm, &q),
        Order::Password { id, text } => desk.answer(id, Some(text)),
        Order::Cancel(id) => desk.answer(id, None),
    }
}
