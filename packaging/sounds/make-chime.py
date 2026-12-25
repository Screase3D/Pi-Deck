#!/usr/bin/env python3
"""Writes the sound of the timer: three soft notes, each like a small bell."""

import math
import struct
import sys
import wave

RATE = 22050
NOTES = [(0.0, 659.26), (0.22, 783.99), (0.44, 1046.5)]
PARTIALS = [(1.0, 1.0, 3.2), (2.0, 0.35, 5.0), (3.01, 0.14, 8.0), (4.2, 0.06, 12.0)]
LENGTH = 1.9

samples = []
for i in range(int(RATE * LENGTH)):
    t = i / RATE
    value = 0.0
    for start, tone in NOTES:
        if t < start:
            continue
        at = t - start
        attack = min(1.0, at / 0.006)
        value += attack * sum(a * math.exp(-d * at) * math.sin(2 * math.pi * tone * f * at) for f, a, d in PARTIALS)
    end = min(1.0, (LENGTH - t) / 0.15)
    samples.append(int(max(-1.0, min(1.0, value * 0.3 * end)) * 32767))

with wave.open(sys.argv[1], "wb") as out:
    out.setnchannels(1)
    out.setsampwidth(2)
    out.setframerate(RATE)
    out.writeframes(struct.pack(f"<{len(samples)}h", *samples))
