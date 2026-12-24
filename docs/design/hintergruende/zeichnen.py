#!/usr/bin/env python3
"""Draws the pictures for the start page: docs/design/hintergruende/zeichnen.py

Everything is made of plain shapes in the colours of the design. A scene has
a picture behind and parts in front of it that move a little on their own.
Needs rsvg-convert (librsvg2-bin) and convert (imagemagick).

The start page puts its text on the left, up to about 430, a card from 700 and
217 on, and the header on the first 60. What matters belongs in between.
"""

import math
import pathlib
import random
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE.parents[2] / "ui/shell/images"
LOGIN = OUT.parents[1] / "login/background.jpg"
W, H = 1024, 410
SCALE = 1.5


def grad(name, *stops, x2=0, y2=1, units=""):
    body = "".join(
        f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a[0] if a else 1}"/>' for o, c, *a in stops
    )
    return f'<linearGradient id="{name}" x1="0" y1="0" x2="{x2}" y2="{y2}" {units}>{body}</linearGradient>'


def rect(x, y, w, h, fill, **more):
    extra = "".join(f' {k.replace("_", "-")}="{v}"' for k, v in more.items())
    return f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="{fill}"{extra}/>'


def circle(x, y, r, fill, **more):
    extra = "".join(f' {k.replace("_", "-")}="{v}"' for k, v in more.items())
    return f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="{fill}"{extra}/>'


def poly(points, fill, **more):
    extra = "".join(f' {k.replace("_", "-")}="{v}"' for k, v in more.items())
    return f'<polygon points="{" ".join(f"{x:.1f},{y:.1f}" for x, y in points)}" fill="{fill}"{extra}/>'


def path(d, fill="none", **more):
    extra = "".join(f' {k.replace("_", "-")}="{v}"' for k, v in more.items())
    return f'<path d="{d}" fill="{fill}"{extra}/>'


def smooth(points, bottom=None):
    """A soft line through the points, closed at the bottom if wanted."""
    d = f"M{points[0][0]:.1f} {points[0][1]:.1f}"
    for i in range(len(points) - 1):
        p0 = points[max(0, i - 1)]
        p1, p2 = points[i], points[i + 1]
        p3 = points[min(len(points) - 1, i + 2)]
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        d += f"C{c1[0]:.1f} {c1[1]:.1f} {c2[0]:.1f} {c2[1]:.1f} {p2[0]:.1f} {p2[1]:.1f}"
    if bottom is not None:
        d += f"L{points[-1][0]:.1f} {bottom}L{points[0][0]:.1f} {bottom}Z"
    return d


def ridge(rnd, y, rough, step=60, x0=-60, x1=W + 60):
    """Mountains with sharp edges."""
    points, x, up = [], x0, True
    while x <= x1:
        points.append((x, y + (-1 if up else 1) * rnd.uniform(0.35, 1) * rough))
        x += step * rnd.uniform(0.55, 1.35)
        up = not up
    points.append((x1 + step, y))
    return points


def closed(points, bottom=H + 20):
    return points + [(points[-1][0], bottom), (points[0][0], bottom)]


def pine(x, foot, h, fill, trunk=True):
    out = rect(x - h * 0.025, foot - h * 0.12, h * 0.05, h * 0.14, fill) if trunk else ""
    for k in range(4):
        top = foot - h + k * h * 0.2
        half = h * (0.09 + 0.055 * k)
        out += poly([(x, top), (x + half, top + h * 0.33), (x - half, top + h * 0.33)], fill)
    return out


def birds(places, ink):
    return "".join(
        path(f"M{x - s} {y - s * 0.5}L{x} {y}L{x + s} {y - s * 0.5}", stroke=ink, stroke_width=s * 0.3,
             stroke_linecap="round", stroke_linejoin="round") for x, y, s in places
    )


# ---------------------------------------------------------------- scenes
# Each returns the definitions, the picture behind and the moving parts as
# (name, x, y, width, height, content).


def mountains():
    rnd = random.Random(12)
    defs = grad("sky", (0, "#2B3245"), (0.35, "#6A4450"), (0.68, "#D07A55"), (1, "#F2B47E"))
    defs += grad("mist", (0, "#F2B47E", 0), (1, "#F2B47E", 0.5))
    back = rect(0, 0, W, H, "url(#sky)")
    back += circle(556, 146, 70, "#FDE3BC")
    far = [(-20, 250), (70, 196), (120, 214), (205, 142), (262, 190), (330, 168), (400, 226), (470, 196),
           (560, 236), (650, 170), (712, 204), (800, 120), (866, 178), (930, 150), (1050, 216)]
    back += poly(closed(far), "#A5614F")
    # Sides without sun.
    for a, b, c in [((205, 142), (262, 190), (214, 300)), ((800, 120), (866, 178), (806, 300)), ((650, 170), (712, 204), (660, 300)), ((70, 196), (120, 214), (76, 300))]:
        back += poly([a, b, (b[0] - 6, c[1]), c], "#8C4F48")
    back += rect(0, 170, W, 110, "url(#mist)")
    middle = [(-20, 268), (90, 236), (180, 276), (300, 218), (372, 262), (450, 240), (540, 288), (640, 246), (730, 280), (860, 226), (960, 268), (1050, 244)]
    back += poly(closed(middle), "#5B4353")
    back += poly([(300, 218), (372, 262), (360, 350), (308, 350)], "#4D3A4B")
    back += poly([(860, 226), (960, 268), (950, 350), (870, 350)], "#4D3A4B")
    back += path(smooth([(-20, 322), (140, 292), (330, 326), (520, 300), (730, 330), (900, 304), (1050, 318)], H + 10), "#363548")
    back += birds([(420, 96, 13), (462, 116, 10), (392, 122, 9)], "#2B2430")
    front = path(smooth([(0, 96), (150, 74), (330, 104), (560, 84), (800, 108), (1000, 78), (1104, 92)], 172), "#1D2230")
    for x in [14, 44, 78, 104, 142, 610, 652, 690, 742, 930, 962, 1000, 1042, 1080]:
        h = rnd.uniform(58, 96)
        front += pine(x, 104 + rnd.uniform(-6, 4), h, "#1D2230")
    return defs, back, [("trees", -40, 262, 1104, 160, front)]


def city():
    rnd = random.Random(5)
    defs = grad("sky", (0, "#20263A"), (0.4, "#6B3B47"), (0.75, "#D9693F"), (1, "#F4A765"))
    defs += grad("sun", (0, "#FFE4B8"), (1, "#F79C5B"))
    back = rect(0, 0, W, H, "url(#sky)")
    for _ in range(46):
        back += circle(rnd.uniform(0, W), rnd.uniform(4, 92), rnd.choice([0.8, 1, 1.4]), "#F6DDBF", opacity=f"{rnd.uniform(0.3, 0.9):.2f}")
    back += circle(566, 176, 104, "url(#sun)")
    # The sun sinks into haze.
    back += '<clipPath id="disc"><circle cx="566" cy="176" r="104"/></clipPath><g clip-path="url(#disc)">'
    for i, y in enumerate([150, 166, 183, 201, 220]):
        back += rect(455, y, 222, 2 + 1.5 * i, "#C45B40", opacity=0.8)
    back += "</g>"

    def houses(low, high, wide, fill, ground, light=None, chance=0.0, start=-10, antennas=False):
        out, x = "", start
        while x < W + 90:
            w = rnd.uniform(*wide)
            top = ground - rnd.uniform(low, high)
            out += rect(x, top, w + 0.6, H - top + 20, fill)
            kind = rnd.random()
            if kind < 0.22:
                out += rect(x + w * 0.2, top - 12, w * 0.6, 13, fill)
            elif kind < 0.36:
                out += poly([(x, top + 0.5), (x + w, top + 0.5), (x + w, top - 16)], fill)
            if antennas and kind > 0.72:
                out += rect(x + w * 0.5, top - 34, 2, 35, fill) + circle(x + w * 0.5 + 1, top - 35, 2.2, "#F2603C")
            if light:
                for r in range(int((ground - top) / 13)):
                    for c in range(int((w - 10) / 11)):
                        if rnd.random() < chance:
                            out += rect(x + 7 + c * 11, top + 9 + r * 13, 5, 7, light, opacity=f"{rnd.uniform(0.55, 1):.2f}")
            x += w
        return out

    back += houses(70, 150, (34, 70), "#8C4A45", 330)
    back += houses(60, 128, (40, 84), "#4E3443", 346, "#F4A765", 0.10)
    front = houses(48, 108, (56, 104), "#1C1D29", 150, "#F7C07A", 0.2, antennas=True)
    return defs, back, [("houses", -40, 250, 1104, 170, front)]


def desert():
    defs = grad("sky", (0, "#3E5A66"), (0.45, "#A58A78"), (0.8, "#F0B483"), (1, "#F6CC9C"))
    back = rect(0, 0, W, H, "url(#sky)")
    back += circle(610, 120, 46, "#FFF0D2")
    back += circle(610, 120, 66, "#FFF0D2", opacity=0.22)
    # Table mountains.
    back += poly([(60, 262), (84, 190), (176, 184), (196, 214), (222, 216), (246, 262)], "#B26B4F")
    back += poly([(176, 184), (196, 214), (222, 216), (246, 262), (190, 262)], "#99573F")
    back += poly([(760, 262), (778, 204), (806, 160), (884, 156), (904, 206), (950, 262)], "#B26B4F")
    back += poly([(884, 156), (904, 206), (950, 262), (888, 262)], "#99573F")
    back += rect(0, 258, W, 160, "#D98C5F")
    back += path(smooth([(-20, 270), (180, 244), (360, 282), (600, 250), (820, 284), (1050, 256)], H + 10), "#CF7D50")
    back += path("M180 244C250 252 300 280 360 282C300 292 220 290 130 330C160 300 190 270 180 244Z", "#B5653F")
    back += path("M600 250C680 252 740 282 820 284C740 300 640 300 540 340C590 306 620 276 600 250Z", "#B5653F")
    back += birds([(424, 92, 12), (386, 110, 9)], "#3B2F2D")
    ink = "#4A2D2A"
    front = path(smooth([(0, 92), (210, 60), (430, 104), (700, 82), (900, 112), (1104, 74)], 180), "#7C4431")
    front += path("M210 60C300 70 360 100 430 104C340 112 230 120 120 180L0 180L0 150C100 140 190 100 210 60Z", "#653527")

    def cactus(x, y, s):
        return path(f"M{x} {y}V{y - 78 * s}", stroke=ink, stroke_width=13 * s, stroke_linecap="round") + path(
            f"M{x} {y - 30 * s}H{x - 20 * s}V{y - 52 * s}M{x} {y - 40 * s}H{x + 20 * s}V{y - 66 * s}",
            stroke=ink, stroke_width=9 * s, stroke_linecap="round", stroke_linejoin="round")

    front += cactus(500, 104, 1.0) + cactus(566, 98, 0.55) + cactus(1010, 100, 0.8)
    for x, y, w in [(470, 112, 22), (536, 108, 30), (960, 114, 26), (90, 96, 24)]:
        front += path(f"M{x} {y}q{w / 2} -{w * 0.5} {w} 0Z", "#5B3024")
    return defs, back, [("sand", -40, 246, 1104, 176, front)]


def space():
    rnd = random.Random(3)
    defs = grad("sky", (0, "#11131D"), (0.6, "#1E1C2B"), (1, "#3A2530"))
    defs += grad("planet", (0, "#F6B679"), (0.5, "#E8703A"), (1, "#8E3B2B"), x2=0.8)
    defs += grad("moon", (0, "#C9C3B6"), (1, "#7E7A75"), x2=0.8)
    defs += grad("flame", (0, "#FFE4B8"), (0.5, "#F2A03C"), (1, "#E8703A", 0))
    back = rect(0, 0, W, H, "url(#sky)")
    for _ in range(150):
        back += circle(rnd.uniform(0, W), rnd.uniform(0, H), rnd.choice([0.7, 0.9, 1.2, 1.7]), rnd.choice(["#FAF9F5", "#F2C29A", "#8FB4CE"]), opacity=f"{rnd.uniform(0.25, 0.95):.2f}")
    for x, y, s in [(262, 134, 7), (890, 60, 6), (470, 230, 5)]:
        back += path(f"M{x} {y - s}Q{x} {y} {x + s} {y}Q{x} {y} {x} {y + s}Q{x} {y} {x - s} {y}Q{x} {y} {x} {y - s}Z", "#FAF9F5")
    cx, cy, r = 690, 160, 84
    ring = f'<g transform="rotate(-16 {cx} {cy})">'
    back += ring + "".join(
        f'<ellipse cx="{cx}" cy="{cy}" rx="{a}" ry="{a * 0.2:.1f}" fill="none" stroke="{c}" stroke-width="{w}"/>'
        for a, c, w in [(158, "#8C6A58", 9), (137, "#C99A74", 13)]) + "</g>"
    back += f'<clipPath id="ball"><circle cx="{cx}" cy="{cy}" r="{r}"/></clipPath><g clip-path="url(#ball)">'
    back += circle(cx, cy, r, "url(#planet)")
    for y, h, c in [(-58, 13, "#FBD09C"), (-26, 9, "#C9562F"), (4, 20, "#F29A5C"), (44, 11, "#B34A2E")]:
        back += f'<g transform="rotate(-16 {cx} {cy})">' + rect(cx - 110, cy + y, 220, h, c, opacity=0.55) + "</g>"
    back += circle(cx - 34, cy - 30, r * 1.24, "none", stroke="#1E1420", stroke_width=52, opacity=0.38)
    back += "</g>"
    # The part of the ring in front.
    back += f'<clipPath id="near"><rect x="{cx - 200}" y="{cy}" width="400" height="80"/></clipPath>'
    back += f'<g transform="rotate(-16 {cx} {cy})"><g clip-path="url(#near)">' + "".join(
        f'<ellipse cx="{cx}" cy="{cy}" rx="{a}" ry="{a * 0.2:.1f}" fill="none" stroke="{c}" stroke-width="{w}"/>'
        for a, c, w in [(158, "#A67E68", 9), (137, "#EBBE92", 13)]) + "</g></g>"
    back += circle(352, 92, 20, "url(#moon)") + circle(346, 87, 4, "#8C877F") + circle(358, 98, 3, "#6E6A66") + circle(355, 84, 2, "#6E6A66")
    ground = path(smooth([(0, 70), (260, 34), (552, 22), (840, 34), (1104, 70)], 130), "#3B2A33")
    ground += path(smooth([(0, 86), (260, 52), (552, 41), (840, 52), (1104, 86)], 130), "#2A2029")
    for x, y, a in [(470, 58, 26), (640, 72, 18), (820, 60, 22), (240, 72, 20), (950, 86, 16)]:
        ground += f'<ellipse cx="{x}" cy="{y}" rx="{a}" ry="{a * 0.26:.1f}" fill="#1F181F"/>'
    s = '<g transform="translate(60 74) rotate(38)">'
    s += path("M-8 34Q0 74 8 34Z", "url(#flame)")
    s += path("M0 -46C18 -26 18 8 11 34H-11C-18 8 -18 -26 0 -46Z", "#FAF9F5")
    s += path("M0 -46C18 -26 18 8 11 34H0Z", "#CFC8BA")
    s += path("M0 -46C7 -38 11 -30 13.4 -20H-13.4C-11 -30 -7 -38 0 -46Z", "#E8703A")
    s += path("M-13 10L-27 36L-10 32ZM13 10L27 36L10 32Z", "#E8703A")
    s += circle(0, -4, 7, "#2A3B4C") + circle(0, -4, 7, "none", stroke="#8A8578", stroke_width=2.4) + "</g>"
    return defs, back, [("ground", -40, 292, 1104, 130, ground), ("rocket", 432, 150, 130, 150, s)]


def aurora():
    rnd = random.Random(8)
    defs = grad("sky", (0, "#0E1826"), (0.55, "#16303F"), (1, "#2B5560"))
    defs += grad("light", (0, "#5BE0B0", 0), (0.55, "#5BE0B0", 0.75), (1, "#A5F2C8", 0))
    defs += grad("light2", (0, "#B07BD0", 0), (0.5, "#6FC9D8", 0.6), (1, "#7BE8C0", 0))
    defs += '<filter id="soft" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="9"/></filter>'
    defs += '<filter id="less"><feGaussianBlur stdDeviation="3"/></filter>'
    back = rect(0, 0, W, H, "url(#sky)")
    for _ in range(110):
        back += circle(rnd.uniform(0, W), rnd.uniform(0, 210), rnd.choice([0.7, 1, 1.4]), "#EAF4F0", opacity=f"{rnd.uniform(0.25, 0.9):.2f}")

    def curtain(fill, base, height, phase, width):
        out = ""
        for i in range(int(W / width) + 9):
            x = (i - 1) * width
            y = base + 26 * math.sin(x / 120 + phase) + 14 * math.sin(x / 53 + phase * 2)
            h = height * (0.72 + 0.28 * math.sin(x / 37 + phase * 3))
            out += rect(x, y - h, width + 1.2, h, fill, opacity=f"{0.62 + 0.3 * math.sin(x / 71 + phase):.2f}")
        return out

    back += '<g filter="url(#soft)">' + curtain("url(#light2)", 168, 170, 2.1, 11) + "</g>"
    back += '<g filter="url(#less)" transform="skewX(-8)">' + curtain("url(#light)", 204, 150, 0.4, 9) + "</g>"
    hills = [(-20, 246), (90, 204), (160, 232), (270, 176), (350, 226), (450, 200), (540, 240), (640, 196), (730, 232), (850, 172), (940, 222), (1050, 190)]
    back += poly(closed(hills), "#12242F")
    for x, y in [(270, 176), (850, 172), (640, 196), (90, 204)]:
        back += poly([(x, y), (x + 22, y + 14), (x + 10, y + 15), (x + 2, y + 24), (x - 7, y + 14), (x - 19, y + 15)], "#C9DAD8")
    # A lake that gives the light back.
    back += rect(0, 268, W, 150, "#1D4350")
    for i in range(26):
        y = 272 + i * 5.4
        w = rnd.uniform(60, 260)
        back += rect(rnd.uniform(-40, W), y, w, 2.2, rnd.choice(["#4FBF9E", "#2F7F80", "#7FE3C0"]), opacity=f"{rnd.uniform(0.18, 0.55):.2f}", rx=1.1)
    ink = "#0A141B"
    front = path(smooth([(0, 112), (240, 96), (420, 118), (600, 100), (800, 122), (1104, 92)], 176), ink)
    for x, h in [(18, 96), (56, 120), (92, 84), (130, 104), (700, 92), (738, 118), (778, 78), (980, 88), (1016, 122), (1056, 100), (1090, 112)]:
        front += pine(x, 112, h, ink)
    # A hut where somebody is still awake.
    front += path("M612 100V74L640 54L668 74V100Z", "#1B2A33") + path("M604 78L640 50L676 78L672 82L640 57L608 82Z", "#0E1A21")
    front += rect(654, 48, 7, 16, "#0E1A21") + rect(622, 78, 14, 13, "#FFC56E") + rect(645, 78, 13, 22, "#0E1A21")
    front += rect(628.4, 78, 1.3, 13, "#1B2A33") + rect(622, 84, 14, 1.3, "#1B2A33")
    return defs, back, [("shore", -40, 250, 1104, 172, front)]


def board():
    rnd = random.Random(21)
    defs = grad("ground", (0, "#1E2A28"), (0.6, "#1B2322"), (1, "#141413"))
    back = rect(0, 0, W, H, "url(#ground)")
    copper, bright = "#35504A", "#E8703A"
    lit = ""

    def trace(points, colour, width):
        d = "M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in points)
        return path(d, stroke=colour, stroke_width=width, stroke_linejoin="round", stroke_linecap="round")

    def via(x, y, colour, hole="#1B2322"):
        return circle(x, y, 5, colour) + circle(x, y, 2, hole)

    cx, cy, half = 596, 150, 74
    # Bundles leave the chip on every side and bend by 45 degrees.
    pins = 11
    for side in range(4):
        for i in range(pins):
            off = -half + 14 + i * (2 * half - 28) / (pins - 1)
            fan = (i - (pins - 1) / 2) * 13
            first = 16 + abs(i - (pins - 1) / 2) * 9
            length = rnd.uniform(110, 420)
            bend = fan - off * 0.1
            if side == 0:
                p = [(cx + half + 8, cy + off), (cx + half + 8 + first, cy + off), (cx + half + 8 + first + abs(bend), cy + off + bend), (cx + half + first + length, cy + off + bend)]
            elif side == 1:
                p = [(cx - half - 8, cy + off), (cx - half - 8 - first, cy + off), (cx - half - 8 - first - abs(bend), cy + off + bend), (cx - half - first - length * 1.3, cy + off + bend)]
            elif side == 2:
                length *= 0.5
                p = [(cx + off, cy + half + 8), (cx + off, cy + half + 8 + first), (cx + off + bend, cy + half + 8 + first + abs(bend)), (cx + off + bend, cy + half + first + length)]
            else:
                length *= 0.2
                p = [(cx + off, cy - half - 8), (cx + off, cy - half - 8 - first), (cx + off + bend, cy - half - 8 - first - abs(bend)), (cx + off + bend, cy - half - first - length)]
            back += trace(p, copper, 3) + via(*p[-1], copper)
            if rnd.random() < 0.3:
                lit += trace(p, bright, 3) + via(*p[-1], bright)
            x, y = p[0]
            pad = (14, 6) if side < 2 else (6, 14)
            back += rect(x - pad[0] / 2, y - pad[1] / 2, *pad, "#B9A98C")
    # Other parts.
    for x, y, w, h in [(56, 14, 62, 40), (300, 8, 26, 26), (386, 20, 44, 30), (880, 56, 70, 46), (820, 40, 30, 18), (420, 330, 56, 34), (60, 300, 40, 60)]:
        back += rect(x + 3, y + 4, w, h, "#0E1312", rx=3, opacity=0.6) + rect(x, y, w, h, "#24221F", rx=3) + circle(x + 7, y + 7, 2, "#6E6A5F")
        for i in range(int(w / 10)):
            back += rect(x + 5 + i * 10, y - 5, 4, 5, "#B9A98C") + rect(x + 5 + i * 10, y + h, 4, 5, "#B9A98C")
    for x, y in [(300, 118), (316, 118), (332, 118), (760, 44), (776, 44), (792, 44), (210, 150), (210, 166), (940, 140), (956, 140)]:
        back += rect(x, y, 9, 16, "#B9A98C", rx=1) + rect(x, y + 4, 9, 8, "#6B4A34")
    back += rect(cx - half + 5, cy - half + 8, 2 * half, 2 * half, "#0C100F", rx=8, opacity=0.6)
    back += rect(cx - half, cy - half, 2 * half, 2 * half, "#201E1C", rx=8)
    back += rect(cx - half + 14, cy - half + 14, 2 * half - 28, 2 * half - 28, "#2B2926", rx=5)
    back += circle(cx - half + 11, cy + half - 11, 3, "#6E6A5F")
    mark = "".join(poly([(cx + d + 12, cy - 26), (cx + d + 24, cy - 26), (cx + d + 4, cy + 26), (cx + d - 8, cy + 26)], bright) for d in (-22, 6))
    return defs, back + mark, [("lit", 0, 0, W, H, lit)]


def slashes():
    """The two strokes of the logo as a monument in the dunes."""
    rnd = random.Random(31)
    defs = grad("sky", (0, "#1C1E30"), (0.45, "#5A3550"), (0.78, "#C8593F"), (1, "#F5A862"))
    defs += grad("stone", (0, "#F6A46A"), (0.5, "#E8703A"), (1, "#8E3522"))
    defs += grad("side", (0, "#A8472B"), (1, "#4F2028"))
    defs += grad("glow", (0, "#FFD9A0", 0.55), (1, "#FFD9A0", 0))
    back = rect(0, 0, W, H, "url(#sky)")
    for _ in range(80):
        back += circle(rnd.uniform(0, W), rnd.uniform(0, 130), rnd.choice([0.7, 1, 1.4]), "#F8E4CC", opacity=f"{rnd.uniform(0.25, 0.9):.2f}")
    back += circle(576, 262, 78, "#FFE0AC") + circle(576, 262, 112, "#FFD9A0", opacity=0.16) + circle(576, 262, 150, "#FFD9A0", opacity=0.1)
    # Away from the text, also from the one of the login screen.
    for x, y, w in [(712, 118, 190), (404, 136, 96), (838, 172, 150)]:
        back += rect(x, y, w, 5, "#F2B184", rx=2.5, opacity=0.35) + rect(x + 34, y + 9, w * 0.5, 4, "#F2B184", rx=2, opacity=0.25)
    back += path(smooth([(-20, 286), (150, 268), (360, 292), (560, 276), (760, 296), (1050, 270)], H + 10), "#8A3F45")
    # Two leaning blocks, each with a side in the shade.
    for x in (478, 566):
        top, foot, wide, lean = 74, 330, 46, 76
        back += poly([(x + lean + wide, top), (x + lean + wide + 13, top + 9), (x + wide + 13, foot), (x + wide, foot)], "url(#side)")
        back += poly([(x + lean, top), (x + lean + wide, top), (x + wide, foot), (x, foot)], "url(#stone)")
        for k in range(1, 5):
            y = top + k * 53
            shift = lean * (1 - (y - top) / (foot - top))
            back += rect(x + shift, y, wide, 1.6, "#7C2F20", opacity=0.45)
    back += path(smooth([(-20, 330), (190, 300), (430, 332), (640, 310), (830, 334), (1050, 300)], H + 10), "#5C2B3A")
    front = path(smooth([(0, 74), (210, 44), (470, 82), (720, 52), (930, 84), (1104, 58)], 150), "#34202F")
    # Somebody has come to see it.
    for x, y, h in [(470, 83, 23), (491, 81, 17)]:
        front += path(f"M{x - 5} {y}L{x - 3} {y - h}Q{x} {y - h - 6} {x + 3} {y - h}L{x + 5} {y}Z", "#170F18") + circle(x, y - h - 7, h * 0.17, "#170F18")
    return defs, back, [("dune", -40, 272, 1104, 150, front)]


def grid():
    """A road of light into a striped sun."""
    defs = grad("sky", (0, "#14121F"), (0.6, "#3A1E3F"), (1, "#8E3350"))
    defs += grad("sun", (0, "#FFD08A"), (0.55, "#F2703C"), (1, "#C93A5A"))
    defs += grad("floor", (0, "#5B1F45"), (0.4, "#221529"), (1, "#141413"))
    rnd = random.Random(17)
    horizon = 268
    back = rect(0, 0, W, H, "url(#sky)")
    for _ in range(90):
        back += circle(rnd.uniform(0, W), rnd.uniform(0, 200), rnd.choice([0.7, 1, 1.5]), "#F6D9E0", opacity=f"{rnd.uniform(0.2, 0.9):.2f}")
    cx = 600
    back += circle(cx, 178, 124, "#F2703C", opacity=0.16)
    back += f'<clipPath id="disc"><circle cx="{cx}" cy="178" r="104"/></clipPath><g clip-path="url(#disc)">' + rect(cx - 110, 60, 220, 230, "url(#sun)")
    for i in range(7):
        back += rect(cx - 110, 172 + i * 14.5, 220, 2 + i * 1.5, "#3E1F41")
    back += "</g>"
    for side in (-1, 1):
        rough = random.Random(5 + side)
        points = [(cx + side * 150, horizon)]
        x = 175
        while x < 700:
            points.append((cx + side * x, horizon - rough.uniform(16, 36 + x * 0.13)))
            x += rough.uniform(26, 56)
        points.append((cx + side * 720, horizon))
        back += poly(points, "#23152C")
        for a, b in zip(points[1:-1], points[2:]):
            back += path(f"M{a[0]:.0f} {a[1]:.0f}L{b[0]:.0f} {b[1]:.0f}M{a[0]:.0f} {a[1]:.0f}L{a[0] + side * 12:.0f} {horizon}", stroke="#E8703A", stroke_width=1.1, opacity=0.65)
    back += rect(0, horizon, W, H - horizon, "url(#floor)")
    back += rect(0, horizon - 1, W, 2.4, "#FFB27A")
    lines = ""
    for i in range(-26, 27):
        lines += path(f"M{cx + i * 17} {horizon}L{cx + i * 150} {H + 20}", stroke="#E8703A", stroke_width=1.5, opacity=f"{max(0.12, 0.75 - abs(i) * 0.024):.2f}")
    y, gap = horizon + 4, 5.0
    while y < H + 10:
        lines += rect(-20, y, W + 40, 1 + gap * 0.05, "#E8703A", opacity=0.62)
        y += gap
        gap *= 1.36
    return defs, back, [("lines", 0, 0, W, H, lines)]


def desk():
    """The deck itself, late at night."""
    rnd = random.Random(9)
    defs = grad("wall", (0, "#1B1D26"), (1, "#2A2228"))
    defs += grad("sky", (0, "#1A2440"), (1, "#7A4258"))
    defs += grad("table", (0, "#6E4030"), (1, "#331F1D"))
    defs += grad("screen", (0, "#22384A"), (1, "#C8593F"))
    defs += '<radialGradient id="lamp"><stop offset="0" stop-color="#FFC98A" stop-opacity="0.5"/><stop offset="1" stop-color="#FFC98A" stop-opacity="0"/></radialGradient>'
    back = rect(0, 0, W, H, "url(#wall)")
    # A window onto the town.
    back += '<g transform="translate(-86 26)">' + rect(300, 14, 268, 226, "#0F1016", rx=5) + '<clipPath id="pane"><rect x="308" y="22" width="252" height="210"/></clipPath><g clip-path="url(#pane)">' + rect(308, 22, 252, 210, "url(#sky)")
    back += circle(504, 64, 17, "#F6E6C8") + circle(497, 60, 15, "#2E2A48", opacity=0.55)
    for _ in range(26):
        back += circle(rnd.uniform(310, 558), rnd.uniform(24, 130), rnd.choice([0.7, 1.1]), "#FFF3DE", opacity=0.8)
    x = 306
    while x < 562:
        w, top = rnd.uniform(20, 38), rnd.uniform(118, 186)
        back += rect(x, top, w, 130, "#171726")
        for r in range(int((228 - top) / 11)):
            for c in range(int(w / 9)):
                if rnd.random() < 0.34:
                    back += rect(x + 4 + c * 9, top + 6 + r * 11, 4, 5, "#FFC56E", opacity=0.9)
        x += w + 1
    back += "</g>" + rect(431, 22, 6, 210, "#0F1016") + rect(308, 122, 252, 6, "#0F1016") + rect(292, 236, 284, 11, "#23202A", rx=3) + "</g>"
    # A shelf with what a tinkerer needs.
    back += '<g transform="translate(0 26)">' + rect(690, 116, 290, 9, "#4A2E27", rx=2)
    for i, (w, h, c) in enumerate([(15, 58, "#8FB4CE"), (12, 50, "#E8703A"), (18, 64, "#C9BFA8"), (11, 46, "#5E8A72"), (15, 56, "#7A4258")]):
        back += rect(706 + i * 20, 116 - h, w, h, c, rx=1.5) + rect(706 + i * 20, 116 - h + 9, w, 3, "#1B1D26", opacity=0.4)
    for cx, c in [(856, "#E8703A"), (914, "#FAF9F5")]:
        back += circle(cx, 90, 26, "#23202A") + circle(cx, 90, 25, "none", stroke=c, stroke_width=11) + circle(cx, 90, 8, "#141413")
    back += "</g>" + circle(800, 210, 210, "url(#lamp)")
    back += '<g transform="translate(-86 10)">' + path("M872 330L846 236L892 176", stroke="#C9BFA8", stroke_width=6, stroke_linejoin="round", stroke_linecap="round")
    back += '<g transform="translate(890 176) rotate(38)">' + path("M-28 30Q-24 -8 0 -10Q24 -8 28 30Z", "#E8703A") + rect(-16, 30, 32, 5, "#FFE4B8", rx=2) + "</g>"
    back += rect(842, 322, 60, 10, "#C9BFA8", rx=4) + "</g>"
    back += rect(0, 318, W, 100, "url(#table)") + rect(0, 318, W, 3, "#94593F")
    # The deck: screen behind, keyboard in front.
    x0, y0 = 394, 172
    back += poly([(x0 + 14, 340), (x0 + 296, 340), (x0 + 330, 392), (x0 - 20, 392)], "#120E10", opacity=0.45)
    back += rect(x0, y0, 310, 166, "#23211F", rx=12) + rect(x0, y0, 310, 166, "none", rx=12, stroke="#5B554B", stroke_width=2)
    back += rect(x0 + 14, y0 + 13, 282, 136, "url(#screen)", rx=3)
    back += f'<clipPath id="lcd"><rect x="{x0 + 14}" y="{y0 + 13}" width="282" height="136"/></clipPath><g clip-path="url(#lcd)">'
    back += circle(x0 + 198, y0 + 92, 27, "#FFE0AC") + path(smooth([(x0, y0 + 112), (x0 + 70, y0 + 98), (x0 + 150, y0 + 114), (x0 + 230, y0 + 100), (x0 + 310, y0 + 112)], y0 + 160), "#2B2236")
    back += "</g>"
    for d in (0, 17):
        back += poly([(x0 + 66 + d + 11, y0 + 36), (x0 + 66 + d + 20, y0 + 36), (x0 + 66 + d + 9, y0 + 66), (x0 + 66 + d, y0 + 66)], "#FAF9F5")
    back += poly([(x0 + 6, 340), (x0 + 304, 340), (x0 + 322, 384), (x0 - 12, 384)], "#2B2926") + poly([(x0 - 12, 384), (x0 + 322, 384), (x0 + 320, 392), (x0 - 10, 392)], "#171513")
    for r in range(4):
        y = 344 + r * 9
        left, right = x0 + 14 - r * 4, x0 + 226 + r * 1
        step = (right - left) / 12
        for c in range(12):
            back += rect(left + c * step + 1, y, step - 2.4, 6.4, "#E8703A" if (r, c) in ((0, 0), (3, 11)) else "#4A463F", rx=1.4)
    back += poly([(x0 + 240, 344), (x0 + 292, 344), (x0 + 300, 378), (x0 + 242, 378)], "#3A3731")
    cup = path("M8 22H56V60Q56 74 42 74H22Q8 74 8 60Z", "#FAF9F5") + path("M56 32Q74 32 72 46Q70 58 55 58", stroke="#FAF9F5", stroke_width=6)
    cup += '<ellipse cx="32" cy="22" rx="24" ry="5" fill="#C9BFA8"/><ellipse cx="32" cy="22.6" rx="20" ry="3.6" fill="#4A2A20"/>'
    cup += "".join(poly([(20 + d + 6, 40), (20 + d + 11, 40), (20 + d + 5, 58), (20 + d, 58)], "#E8703A") for d in (2, 11))
    steam = path("M18 58Q8 46 18 36T18 12M36 58Q46 44 36 34T38 8", stroke="#FAF9F5", stroke_width=3.4, stroke_linecap="round", opacity=0.34)
    return defs, back, [("cup", 292, 292, 84, 82, cup), ("steam", 296, 246, 56, 66, steam)]


def lighthouse():
    """A clear morning by the sea."""
    defs = grad("sky", (0, "#8CC3DE"), (0.6, "#CFE6EA"), (1, "#F8EBD3"))
    defs += grad("water", (0, "#5BA5BC"), (1, "#2F7C98"))
    rnd = random.Random(4)
    back = rect(0, 0, W, H, "url(#sky)")
    back += circle(884, 116, 34, "#FFF4D6") + circle(884, 116, 58, "#FFF4D6", opacity=0.4)

    def cloud(x, y, s, a=1.0):
        return f'<g opacity="{a}">' + "".join(circle(x + dx * s, y + dy * s, r * s, "#FFFFFF") for dx, dy, r in [(0, 0, 17), (22, -10, 22), (48, -4, 19), (68, 4, 13)]) + rect(x - 14 * s, y, 94 * s, 17 * s, "#FFFFFF", rx=8.5 * s) + "</g>"

    back += cloud(410, 104, 1.0, 0.95) + cloud(700, 96, 0.7, 0.85) + cloud(330, 178, 0.6, 0.8) + cloud(130, 92, 0.8, 0.7) + cloud(906, 146, 0.8, 0.9)
    back += path(smooth([(-20, 262), (90, 238), (210, 254), (330, 246), (430, 264)], 280), "#9FBFC0")
    back += rect(0, 262, W, 160, "url(#water)")
    for _ in range(44):
        y = rnd.uniform(270, 400)
        back += rect(rnd.uniform(-20, W), y, rnd.uniform(18, 74), 2.4, "#CFE9EC", rx=1.2, opacity=f"{rnd.uniform(0.3, 0.8):.2f}")
    back += '<g transform="translate(-150 0)">'
    # The rock, and the tower on it.
    back += poly([(610, 350), (636, 292), (680, 268), (740, 262), (800, 268), (850, 290), (900, 350)], "#7C6A5E")
    back += poly([(740, 262), (800, 268), (850, 290), (900, 350), (770, 350)], "#64544B")
    back += poly([(664, 273), (740, 262), (806, 270), (780, 280), (700, 282)], "#7FA05B")
    foot, top = 268, 92
    back += poly([(714, foot), (728, top), (762, top), (776, foot)], "#FCFAF6")
    for a, b in [(0.0, 0.16), (0.36, 0.54), (0.74, 0.9)]:
        y1, y2 = top + (foot - top) * a, top + (foot - top) * b
        w1, w2 = 17 + 14 * a, 17 + 14 * b
        back += poly([(745 - w1, y1), (745 + w1, y1), (745 + w2, y2), (745 - w2, y2)], "#E8703A")
    back += poly([(745, top), (762, top), (776, foot), (745, foot)], "#1F1C18", opacity=0.12)
    back += rect(720, 84, 50, 8, "#3A3833", rx=2) + rect(730, 60, 30, 24, "#FFE7A8") + rect(743.6, 60, 2.8, 24, "#3A3833") + poly([(724, 60), (745, 40), (766, 60)], "#C5500F") + circle(745, 38, 3.4, "#3A3833")
    back += rect(738, 246, 14, 22, "#3A3833", rx=6) + rect(740, 140, 10, 13, "#3A3833", rx=5) + rect(740, 200, 10, 13, "#3A3833", rx=5)
    back += rect(790, 246, 38, 24, "#FCFAF6") + poly([(784, 247), (809, 230), (834, 247)], "#C5500F") + rect(803, 254, 11, 16, "#33708F")
    back += "</g>"
    for x, y, s in [(690, 170, 11), (718, 184, 8), (770, 140, 9)]:
        back += path(f"M{x - s} {y}Q{x - s / 2} {y - s * 0.7} {x} {y}Q{x + s / 2} {y - s * 0.7} {x + s} {y}", stroke="#3F5A66", stroke_width=2.2, stroke_linecap="round")
    front = path(smooth([(0, 62), (138, 48), (276, 64), (414, 46), (552, 62), (690, 48), (828, 64), (966, 48), (1104, 60)], 130), "#266A86")
    front += path(smooth([(0, 88), (160, 76), (320, 92), (480, 74), (640, 90), (800, 76), (960, 90), (1104, 80)], 130), "#1F5A74")
    boat = path("M6 74H92L78 96H20Z", "#C5500F") + rect(47, 12, 3.4, 62, "#5E584D") + path("M53 14L86 66H53Z", "#FCFAF6") + path("M44 22L16 66H44Z", "#F3E3C6") + path("M6 74H92L89 79H9Z", "#8E3522")
    return defs, back, [("boat", 356, 214, 100, 100, boat), ("waves", -40, 292, 1104, 130, front)]


def balloons():
    """Over fields in the morning."""
    defs = grad("sky", (0, "#F7C79A"), (0.5, "#FBE3C0"), (1, "#FDF3DF"))
    rnd = random.Random(14)
    back = rect(0, 0, W, H, "url(#sky)") + circle(650, 216, 56, "#FFF8E6") + circle(650, 216, 92, "#FFF8E6", opacity=0.45)
    back += poly(closed([(-20, 252), (80, 206), (150, 236), (250, 190), (340, 232), (440, 204), (540, 240), (660, 214), (760, 244), (870, 188), (960, 226), (1050, 200)]), "#D9A991")
    back += poly(closed([(-20, 276), (120, 244), (260, 270), (420, 246), (600, 274), (790, 248), (930, 268), (1050, 246)]), "#BF8A78")
    back += path(smooth([(-20, 296), (200, 280), (420, 300), (640, 284), (860, 302), (1050, 286)], H + 10), "#A9B36B")
    for i in range(1, 7):
        back += path(smooth([(-20, 296 + i * 9), (200, 280 + i * 11), (420, 300 + i * 9), (640, 284 + i * 11), (860, 302 + i * 9), (1050, 286 + i * 11)]), stroke="#98A55C", stroke_width=2.4 + i * 0.4)
    for x, y in [(110, 306), (140, 312), (330, 304), (720, 306), (752, 312), (930, 302), (962, 308)]:
        back += circle(x, y, 11, "#6E7F45") + circle(x + 9, y + 3, 8, "#5F7040") + rect(x - 1, y + 6, 3, 12, "#5B4632")

    def balloon(colours, mark=False):
        out = '<clipPath id="envelope"><path d="M60 6C96 6 112 34 112 60C112 88 86 112 72 128H48C34 112 8 88 8 60C8 34 24 6 60 6Z"/></clipPath><g clip-path="url(#envelope)">'
        for i, (a, b) in enumerate([(8, 24), (24, 42), (42, 78), (78, 96), (96, 112)]):
            out += rect(a, 0, b - a + 0.5, 130, colours[i % len(colours)])
        out += path("M60 6C96 6 112 34 112 60C112 88 86 112 72 128H60Z", "#1F1C18", opacity=0.1) + "</g>"
        if mark:
            out += "".join(poly([(60 + d + 11, 42), (60 + d + 20, 42), (60 + d + 9, 76), (60 + d, 76)], "#C5500F") for d in (-19, -1))
        out += path("M49 128L53 146M71 128L67 146", stroke="#5E584D", stroke_width=1.6) + rect(50, 146, 20, 14, "#8A5A3A", rx=3) + rect(49, 145, 22, 3, "#5B3A28", rx=1.5)
        return out

    def small(x, y, s, colours):
        return f'<g transform="translate({x} {y}) scale({s})">' + balloon(colours).replace("envelope", f"e{x}") + "</g>"

    back += small(840, 92, 0.42, ["#33708F", "#FCFAF6"]) + small(410, 84, 0.36, ["#96610A", "#F0C27A"]) + small(948, 72, 0.3, ["#A3230F", "#F7D9B8"]) + small(300, 150, 0.22, ["#5E7F6B", "#FCFAF6"])
    front = path(smooth([(0, 70), (200, 46), (430, 74), (660, 50), (880, 76), (1104, 52)], 140), "#7E8F4B")
    for _ in range(70):
        x, y = rnd.uniform(0, 1104), rnd.uniform(78, 128)
        front += circle(x, y, rnd.uniform(1.6, 3), rnd.choice(["#FCFAF6", "#F0A03C", "#E8703A", "#F7D9B8"]))
    return defs, back, [("big", 520, 66, 120, 164, balloon(["#FCFAF6", "#E8703A"], True)), ("meadow", -40, 292, 1104, 140, front)]


def plan():
    """The deck as a drawing on paper."""
    defs = grad("paper", (0, "#FBF7EE"), (1, "#EFE7D8"))
    ink, thin, hot = "#4C6475", "#A9B8BE", "#C5500F"
    back = rect(0, 0, W, H, "url(#paper)")
    for i in range(int(W / 16) + 1):
        back += rect(i * 16, 0, 0.6 if i % 5 else 1.2, H, "#CBD6D8", opacity=0.75)
    for i in range(int(H / 16) + 1):
        back += rect(0, i * 16, W, 0.6 if i % 5 else 1.2, "#CBD6D8", opacity=0.75)

    def line(d, colour=ink, w=2.2, **more):
        return path(d, stroke=colour, stroke_width=w, stroke_linejoin="round", stroke_linecap="round", **more)

    def box(x, y, w, h, r=6, colour=ink, wide=2.2, fill="#FBF7EE"):
        return rect(x, y, w, h, fill, rx=r, stroke=colour, stroke_width=wide)

    # From the front.
    x0, y0 = 440, 104
    back += box(x0, y0, 250, 150, 12) + box(x0 + 13, y0 + 13, 224, 118, 3, wide=1.6, fill="#F3EFE4")
    for d in (0, 24):
        back += poly([(x0 + 92 + d + 16, y0 + 44), (x0 + 92 + d + 30, y0 + 44), (x0 + 92 + d + 14, y0 + 100), (x0 + 92 + d, y0 + 100)], hot)
    back += box(x0 - 6, y0 + 156, 262, 84, 10)
    for r in range(4):
        for c in range(12):
            back += rect(x0 + 8 + c * 15.4, y0 + 168 + r * 16, 12, 11.4, "#F3EFE4", rx=2, stroke=ink, stroke_width=1.1)
    back += box(x0 + 200, y0 + 168, 46, 59, 4, wide=1.4, fill="#F3EFE4")
    # From the side, taken apart.
    x1, y1 = 776, 72
    parts = [(0, 7, 104), (36, 5, 98), (72, 11, 82), (112, 9, 70), (152, 16, 104)]
    for i, (dx, w, h) in enumerate(parts):
        back += box(x1 + dx, y1 + (104 - h) / 2, w, h, 2, colour=hot if i == 3 else ink, wide=1.8)
    back += line(f"M{x1 - 16} {y1 + 52}H{x1 + 186}", thin, 1.4, stroke_dasharray="9 5 2 5")
    back += circle(x1 + 116.5, y1 + 52, 14, "#FBF7EE", stroke=hot, stroke_width=1.8) + circle(x1 + 116.5, y1 + 52, 3.4, hot)
    for i, (dx, w, h) in enumerate(parts):
        y = y1 + 128
        back += line(f"M{x1 + dx + w / 2} {y1 + (104 + h) / 2 + 4}V{y - 11}", thin, 1.2) + circle(x1 + dx + w / 2, y, 10, "#FBF7EE", stroke=ink, stroke_width=1.5)
        back += f'<text x="{x1 + dx + w / 2:.1f}" y="{y + 4.2:.1f}" font-family="JetBrains Mono" font-weight="700" font-size="12" text-anchor="middle" fill="{ink}">{i + 1}</text>'
    # Measures.
    back += line(f"M{x0} {y0 - 34}V{y0 - 8}M{x0 + 250} {y0 - 34}V{y0 - 8}", thin, 1.2) + line(f"M{x0 + 8} {y0 - 24}H{x0 + 242}", ink, 1.4)
    back += poly([(x0 + 1, y0 - 24), (x0 + 10, y0 - 28), (x0 + 10, y0 - 20)], ink) + poly([(x0 + 249, y0 - 24), (x0 + 240, y0 - 28), (x0 + 240, y0 - 20)], ink)
    back += rect(x0 + 96, y0 - 32, 58, 16, "#F9F4EA") + f'<text x="{x0 + 125}" y="{y0 - 19}" font-family="JetBrains Mono" font-weight="700" font-size="13" text-anchor="middle" fill="{ink}">1024</text>'
    back += line(f"M{x0 - 40} {y0}H{x0 - 8}M{x0 - 40} {y0 + 150}H{x0 - 8}", thin, 1.2) + line(f"M{x0 - 30} {y0 + 8}V{y0 + 142}", ink, 1.4)
    back += poly([(x0 - 30, y0 + 1), (x0 - 34, y0 + 10), (x0 - 26, y0 + 10)], ink) + poly([(x0 - 30, y0 + 149), (x0 - 34, y0 + 140), (x0 - 26, y0 + 140)], ink)
    back += f'<g transform="translate({x0 - 30} {y0 + 75}) rotate(-90)">' + rect(-22, -8, 44, 16, "#F8F3E8") + f'<text x="0" y="4.6" font-family="JetBrains Mono" font-weight="700" font-size="13" text-anchor="middle" fill="{ink}">600</text></g>'
    # A pencil lies on it.
    pencil = '<g transform="translate(20 98) rotate(-24)">' + rect(26, -7, 150, 14, "#E8703A") + rect(26, -2.4, 150, 4.8, "#F6A46A") + poly([(26, -7), (26, 7), (2, 0)], "#F3DDBB") + poly([(9, -2.2), (9, 2.2), (2, 0)], "#3A3833")
    pencil += rect(176, -7, 12, 14, "#BDB8AB") + rect(188, -7, 13, 14, "#A3230F", rx=4) + "</g>"
    return defs, back, [("pencil", 146, 96, 220, 110, pencil)]


def antenna():
    """Signals over the hills."""
    defs = grad("sky", (0, "#A8C9D6"), (0.55, "#E6E3CF"), (1, "#F9D7A8"))
    defs += grad("mist", (0, "#FBEBCF", 0), (1, "#FBEBCF", 0.8))
    back = rect(0, 0, W, H, "url(#sky)") + circle(846, 150, 40, "#FFF6DC") + circle(846, 150, 68, "#FFF6DC", opacity=0.4)
    back += poly(closed([(-20, 238), (110, 196), (230, 232), (360, 186), (470, 226), (600, 200), (720, 238), (850, 206), (1050, 236)]), "#B9C4B4")
    back += rect(0, 190, W, 120, "url(#mist)")
    back += path(smooth([(-20, 292), (180, 262), (400, 286), (600, 252), (800, 286), (1050, 262)], H + 10), "#8DA385")
    # The mast.
    x, foot, top = 560, 266, 106
    ink = "#4C4A44"
    back += path(f"M{x - 26} {foot}L{x - 4} {top}M{x + 26} {foot}L{x + 4} {top}", stroke=ink, stroke_width=3.4, stroke_linecap="round")
    steps = 9
    for i in range(steps):
        a, b = i / steps, (i + 1) / steps
        wa, wb = 26 - 22 * a, 26 - 22 * b
        ya, yb = foot + (top - foot) * a, foot + (top - foot) * b
        back += path(f"M{x - wa:.1f} {ya:.1f}L{x + wb:.1f} {yb:.1f}M{x + wa:.1f} {ya:.1f}L{x - wb:.1f} {yb:.1f}M{x - wb:.1f} {yb:.1f}H{x + wb:.1f}", stroke=ink, stroke_width=1.7)
        if i % 3 == 2:
            back += path(f"M{x - wb:.1f} {yb:.1f}H{x + wb:.1f}", stroke="#C5500F", stroke_width=5)
    back += rect(x - 1.8, 82, 3.6, 26, ink) + circle(x, 80, 5.4, "#C5500F")
    back += path(f"M{x - 4} {top + 40}L{x - 210} 286M{x + 4} {top + 40}L{x + 200} 284", stroke="#6E6A5F", stroke_width=1.1)
    back += '<ellipse cx="577" cy="152" rx="8" ry="15" fill="#FCFAF6" stroke="#4C4A44" stroke-width="2"/><ellipse cx="544" cy="180" rx="7" ry="13" fill="#FCFAF6" stroke="#4C4A44" stroke-width="2"/>'
    back += rect(612, 238, 56, 30, "#FCFAF6") + poly([(604, 240), (640, 218), (676, 240)], "#C5500F") + rect(622, 248, 11, 11, "#33708F") + rect(646, 246, 12, 22, "#4C4A44")
    waves = ""
    for i, r in enumerate([30, 54, 80, 108]):
        for side in (-1, 1):
            a1, a2 = math.radians(-34), math.radians(34)
            cx, cy = 130, 124
            waves += path(f"M{cx + side * r * math.cos(a1):.1f} {cy + r * math.sin(a1):.1f}A{r} {r} 0 0 {1 if side > 0 else 0} {cx + side * r * math.cos(a2):.1f} {cy + r * math.sin(a2):.1f}", stroke="#C5500F", stroke_width=4.4 - 0.5 * i, stroke_linecap="round", opacity=f"{0.95 - 0.2 * i:.2f}")
    front = path(smooth([(0, 84), (190, 58), (420, 88), (650, 62), (880, 90), (1104, 66)], 150), "#5F7A5E")
    for px, h in [(30, 74), (64, 92), (102, 64), (142, 82), (860, 78), (896, 98), (934, 70), (1010, 86), (1046, 66), (1084, 90)]:
        front += pine(px, 92, h, "#486049")
    return defs, back, [("waves", 430, -44, 260, 248, waves), ("trees", -40, 272, 1104, 150, front)]


SCENES = {
    "mountains": mountains, "city": city, "desert": desert, "space": space, "aurora": aurora, "board": board,
    "slashes": slashes, "grid": grid, "desk": desk, "lighthouse": lighthouse, "balloons": balloons, "plan": plan,
    "antenna": antenna,
}


def svg(width, height, defs, content, x=0, y=0):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width * SCALE:.0f}" height="{height * SCALE:.0f}" '
            f'viewBox="{x} {y} {width} {height}"><defs>{defs}</defs>{content}</svg>')


def render(text, png):
    subprocess.run(["rsvg-convert", "-o", png], input=text.encode(), check=True)


def main():
    wanted = sys.argv[1:] or list(SCENES)
    with tempfile.TemporaryDirectory() as tmp:
        for name in wanted:
            defs, back, parts = SCENES[name]()
            png = f"{tmp}/back.png"
            render(svg(W, H, defs, back), png)
            subprocess.run(["convert", png, "-quality", "88", OUT / f"{name}.jpg"], check=True)
            whole = back
            for part, x, y, w, h, content in parts:
                file = OUT / f"{name}-{part}.png"
                render(svg(w, h, defs, content), file)
                subprocess.run(["convert", file, "-strip", "-colors", "256", f"PNG8:{tmp}/p.png"], check=True)
                pathlib.Path(f"{tmp}/p.png").replace(file)
                whole += f'<g transform="translate({x} {y})">{content}</g>'
                print(name, part, x, y, w, h)
            render(svg(W, H, defs, whole), png)
            subprocess.run(["convert", png, "-resize", "320x", "-quality", "86", OUT / f"{name}-small.jpg"], check=True)
            if name == "slashes":
                # The login screen shows it without anything moving.
                subprocess.run(["convert", png, "-quality", "88", LOGIN], check=True)
            if pathlib.Path("/tmp/scenes").is_dir():
                subprocess.run(["convert", png, f"/tmp/scenes/{name}.png"], check=True)


main()
