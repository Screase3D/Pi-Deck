#!/usr/bin/env python3
"""Says what the devices of a phone do, see tests/remote.py. Runs on the deck,
needs python3-evdev and root."""
import select
import time

import evdev
from evdev import ecodes as e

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
            known[path] = device if device.name.startswith("Pi-Deck phone") else None
    ours = {d.fd: d for d in known.values() if d}
    if not ours:
        time.sleep(0.1)
        continue
    for fd in select.select(ours, [], [], 0.2)[0]:
        for event in ours[fd].read():
            if event.type == e.EV_KEY and event.value == 1:
                say({e.BTN_LEFT: "click", e.BTN_SOUTH: "south"}.get(event.code, f"key-{event.code}"))
            elif event.type == e.EV_REL and event.code == e.REL_X and event.value > 0:
                say("right")
