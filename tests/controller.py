#!/usr/bin/env python3
"""Plays with a controller the kernel makes, in a machine where Pi-Deck runs.
Needs python3-evdev and root. The program in front must be no game, so that the
controller is a mouse there."""
import queue
import sys
import threading
import time

import evdev
from evdev import AbsInfo, UInput, ecodes as e

KEYS = "Pi-Deck controller as keyboard and mouse"

stick = AbsInfo(0, -32768, 32767, 16, 128, 0)
trigger = AbsInfo(0, 0, 255, 0, 0, 0)
hat = AbsInfo(0, -1, 1, 0, 0, 0)
pad = UInput(
    {
        e.EV_KEY: [e.BTN_SOUTH, e.BTN_EAST, e.BTN_NORTH, e.BTN_WEST, e.BTN_TL, e.BTN_TR,
                   e.BTN_SELECT, e.BTN_START, e.BTN_MODE, e.BTN_THUMBL, e.BTN_THUMBR],
        e.EV_ABS: [(e.ABS_X, stick), (e.ABS_Y, stick), (e.ABS_RX, stick), (e.ABS_RY, stick),
                   (e.ABS_Z, trigger), (e.ABS_RZ, trigger), (e.ABS_HAT0X, hat), (e.ABS_HAT0Y, hat)],
    },
    name="Test Controller", vendor=0x045E, product=0x028E, version=0x110,
)


def fail(text):
    sys.exit(f"controller: {text}")


def find(name):
    for path in evdev.list_devices():
        device = evdev.InputDevice(path)
        if device.name == name:
            return device
    return None


def send(kind, code, value, wait=0.4):
    pad.write(kind, code, value)
    pad.syn()
    time.sleep(wait)


class Listener(threading.Thread):
    """The kernel only keeps a few events for somebody who does not read."""

    def __init__(self, device):
        super().__init__(daemon=True)
        self.device = device
        self.events = queue.SimpleQueue()

    def run(self):
        for event in self.device.read_loop():
            self.events.put(event)

    def heard(self):
        events = []
        while not self.events.empty():
            events.append(self.events.get())
        return events


keys = None
for _ in range(20):
    time.sleep(1)
    keys = find(KEYS)
    if keys:
        break
if not keys:
    fail("nobody has taken it")
listener = Listener(keys)
listener.start()
time.sleep(1)
listener.heard()

send(e.EV_ABS, e.ABS_X, 32767, 1.0)
send(e.EV_ABS, e.ABS_X, 0)
way = sum(ev.value for ev in listener.heard() if ev.type == e.EV_REL and ev.code == e.REL_X)
print(f"the pointer went {way} pixels")
if not 700 < way < 1800:
    fail("the pointer does not move as it should")

send(e.EV_ABS, e.ABS_RY, 32767, 1.0)
send(e.EV_ABS, e.ABS_RY, 0)
notches = sum(ev.value for ev in listener.heard() if ev.type == e.EV_REL and ev.code == e.REL_WHEEL)
print(f"the wheel turned {notches} notches")
if notches >= -3:
    fail("the wheel does not turn")

# Away from the edge of the screen, there Pi-Deck has a handle of its own.
send(e.EV_ABS, e.ABS_X, -32768, 0.5)
send(e.EV_ABS, e.ABS_X, 0)
listener.heard()
send(e.EV_KEY, e.BTN_SOUTH, 1)
send(e.EV_KEY, e.BTN_SOUTH, 0)
clicks = [ev.value for ev in listener.heard() if ev.type == e.EV_KEY and ev.code == e.BTN_LEFT]
print(f"clicks: {clicks}")
if clicks != [1, 0]:
    fail("the button does not click")

# The button in the middle leads to Pi-Deck. From then on the controller is
# free again.
send(e.EV_KEY, e.BTN_MODE, 1)
send(e.EV_KEY, e.BTN_MODE, 0, 4)
listener.heard()
send(e.EV_ABS, e.ABS_X, 32767, 1.0)
send(e.EV_ABS, e.ABS_X, 0)
rest = [ev for ev in listener.heard() if ev.type == e.EV_REL]
print(f"{len(rest)} movements in Pi-Deck")
if rest:
    fail("Pi-Deck does not give it back")
print("all good")
