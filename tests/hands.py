#!/usr/bin/env python3
"""Says what the devices of a phone do, see tests/remote.py. Runs on the deck,
needs python3-evdev and root."""
import select
import time

import evdev
from evdev import ecodes as e

# In front of a program without its own controls, Pi-Deck takes the controller
# for itself and makes a mouse and keys of it. Its lower button is a click then.
MAPPED = "Pi-Deck controller as keyboard and mouse"

known = {}
said = set()


def say(word):
    if word not in said:
        said.add(word)
        print(word, flush=True)


end = time.monotonic() + 15
while time.monotonic() < end and said < {"click", "right", "south"}:
    for path in evdev.list_devices():
        if path not in known:
            device = evdev.InputDevice(path)
            known[path] = device if device.name.startswith("Pi-Deck phone") or device.name == MAPPED else None
    ours = {d.fd: d for d in known.values() if d}
    if not ours:
        time.sleep(0.1)
        continue
    for fd in select.select(ours, [], [], 0.2)[0]:
        for event in ours[fd].read():
            if event.type == e.EV_KEY and event.value == 1:
                if ours[fd].name == MAPPED:
                    say("south" if event.code == e.BTN_LEFT else f"mapped-{event.code}")
                else:
                    say({e.BTN_LEFT: "click", e.BTN_SOUTH: "south"}.get(event.code, f"key-{event.code}"))
            elif event.type == e.EV_REL and event.code == e.REL_X and event.value > 0:
                say("right")
