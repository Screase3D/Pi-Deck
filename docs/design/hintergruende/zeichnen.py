#!/usr/bin/env python3
"""Draws the pictures for the start page: docs/design/hintergruende/zeichnen.py

Everything is made of plain shapes in the colours of the design. A scene has
a picture behind and parts in front of it that move a little on their own.
Needs rsvg-convert (librsvg2-bin) and convert (imagemagick).
"""

import math
import pathlib
import random
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE.parents[2] / "ui/shell/images"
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


SCENES = {"mountains": mountains, "city": city, "desert": desert, "space": space, "aurora": aurora, "board": board}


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
            if pathlib.Path("/tmp/scenes").is_dir():
                subprocess.run(["convert", png, f"/tmp/scenes/{name}.png"], check=True)


main()
