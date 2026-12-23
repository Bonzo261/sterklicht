#!/usr/bin/env python3
"""Maakt de beelden van de demoshow (crates/app/src/demoshow/).

De ledwand van de demoshow is 32 x 8 pixels; de beelden zijn daarop gemaakt.
Nodig: Pillow. Gebruik: python3 tools/demobeelden.py
"""
import math
import random
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "crates/app/src/demoshow"
W, H = 32, 8

# Letters van 7 hoog, alleen wat we nodig hebben.
FONT = {
    "S": ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "E": ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
    "R": ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
    "K": ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
    "L": ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
    "I": ["111", "010", "010", "010", "010", "010", "111"],
    "C": ["01110", "10001", "10000", "10000", "10000", "10001", "01110"],
    "H": ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
}
NAVY, YELLOW = (0, 6, 60), (255, 237, 0)


def save_gif(name, frames, ms):
    # Eén kleurenpalet voor alle beelden, zonder rasteren.
    sheet = Image.new("RGB", (frames[0].width, frames[0].height * len(frames)))
    for i, f in enumerate(frames):
        sheet.paste(f, (0, i * f.height))
    palette = sheet.quantize(128, dither=Image.Dither.NONE)
    frames = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    frames[0].save(OUT / name, save_all=True, append_images=frames[1:], duration=ms, loop=0)


def text():
    columns = [0] * W
    for letter in "STERKLICHT":
        rows = FONT[letter]
        for x in range(len(rows[0])):
            columns.append(sum(1 << y for y, r in enumerate(rows) if r[x] == "1"))
        columns.append(0)
    frames = []
    for start in range(len(columns)):
        img = Image.new("RGB", (W, H), NAVY)
        for x in range(W):
            bits = columns[(start + x) % len(columns)]
            for y in range(7):
                if bits >> y & 1:
                    img.putpixel((x, y), YELLOW)
        frames.append(img)
    save_gif("tekst.gif", frames, 80)


def fire():
    rnd = random.Random(7)
    n = 40
    # Per kolom een paar golven die precies rondlopen: zo sluit de GIF aan.
    waves = [[(rnd.randint(1, 4), rnd.random() * math.tau, rnd.uniform(0.4, 1)) for _ in range(3)]
             for _ in range(W)]
    frames = []
    for k in range(n):
        tall = [sum(a * math.sin(math.tau * f * k / n + p) for f, p, a in w) / 3 for w in waves]
        img = Image.new("RGB", (W, H))
        for x in range(W):
            near = (tall[x - 1] + 2 * tall[x] + tall[(x + 1) % W]) / 4
            for y in range(H):
                up = (H - 1 - y) / (H - 1)
                heat = max(0.0, min(1.0, 1.15 - up * 1.25 + near * 0.8))
                img.putpixel((x, y), (int(255 * min(1, heat * 1.6)), int(190 * heat ** 2),
                                      int(50 * max(0, heat - 0.8) * 5)))
        frames.append(img)
    save_gif("vuur.gif", frames, 60)


def sunset():
    w, h = 64, 32
    sky = [(0.0, (30, 0, 90)), (0.35, (170, 10, 90)), (0.6, (255, 90, 0)), (0.7, (255, 170, 20))]
    img = Image.new("RGB", (w, h))
    horizon = 0.7
    for y in range(h):
        v = (y + 0.5) / h
        mirror = v if v <= horizon else horizon - (v - horizon) * 2.2
        for (v0, a), (v1, b) in zip(sky, sky[1:]):
            if v0 <= mirror <= v1:
                t = (mirror - v0) / (v1 - v0)
                base = [p + (q - p) * t for p, q in zip(a, b)]
        for x in range(w):
            sun = math.hypot((x - w / 2 + 0.5) / w * 2, v - 0.55)
            c = base
            if v <= horizon:
                k = max(0.0, min(1.0, (0.24 - sun) / 0.06))
                c = [p + (q - p) * k for p, q in zip(c, (255, 235, 120))]
            else:
                # De zee: donkerder en blauwer, met de zon als streep erin.
                k = max(0.0, 1 - abs(x - w / 2 + 0.5) / 9) * (0.5 + 0.5 * (y % 2))
                c = [p * q for p, q in zip(c, (0.35, 0.3, 0.9))]
                c = [p + (q - p) * k for p, q in zip(c, (255, 180, 60))]
            img.putpixel((x, y), tuple(int(p) for p in c))
    img.save(OUT / "zonsondergang.png")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    text()
    fire()
    sunset()
