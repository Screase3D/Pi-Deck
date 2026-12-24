#!/usr/bin/env python3
"""Draws the pictures of the start screen. Needs Pillow, run it from anywhere.

They are part of the repository, so nobody has to run this for a package."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
FONT = HERE.parent.parent / "ui/shell/fonts/JetBrainsMono-ExtraBold.ttf"
TEXT, ACCENT, EMPTY = (244, 241, 234), (232, 112, 58), (52, 49, 45)


def logo() -> None:
    font = ImageFont.truetype(str(FONT), 92)
    parts = [("PI", TEXT), ("//", ACCENT), ("DECK", TEXT)]
    # A little closer than the font wants it, like in the interface.
    steps = [font.getlength(letter) - 3 for word, _ in parts for letter in word]
    picture = Image.new("RGBA", (int(sum(steps)) + 12, 120), (0, 0, 0, 0))
    draw = ImageDraw.Draw(picture)
    x = 4.0
    for word, colour in parts:
        for letter in word:
            draw.text((x, 4), letter, font=font, fill=colour)
            x += font.getlength(letter) - 3
    picture.crop(picture.getbbox()).save(HERE / "logo.png")


def bar(name: str, colour: tuple[int, int, int]) -> None:
    # Drawn bigger and made smaller, for smooth edges.
    k = 8
    picture = Image.new("RGBA", (22 * k, 26 * k), (*colour, 0))
    ImageDraw.Draw(picture).polygon([(9.5 * k, 0), (22 * k - 1, 0), (12.5 * k, 26 * k), (0, 26 * k)], fill=(*colour, 255))
    picture.resize((22, 26), Image.Resampling.LANCZOS).save(HERE / name)


logo()
bar("bar-on.png", ACCENT)
bar("bar-off.png", EMPTY)
