"""Regenerate assets/commander.ico and commander-256.png.

Four seats around a table: four tiles in the colours of the life buttons on
the app's plum background, square corners like the rest of the app.
Needs Pillow:  python make-icon.py
"""
from pathlib import Path

from PIL import Image, ImageDraw

out = Path(__file__).resolve().parent / "assets"
out.mkdir(exist_ok=True)

S = 1024  # drawn large, scaled down for a clean edge
BG = "#2d1e2f"
TILES = ["#c0140b", "#1d6637", "#6b5a78", "#c99a1c"]  # clockwise from top-left

im = Image.new("RGBA", (S, S), BG)
d = ImageDraw.Draw(im)
pad, gap = 96, 64
cell = (S - 2 * pad - gap) // 2
spots = [(0, 0), (1, 0), (1, 1), (0, 1)]
for colour, (cx, cy) in zip(TILES, spots):
    x = pad + cx * (cell + gap)
    y = pad + cy * (cell + gap)
    d.rectangle((x, y, x + cell, y + cell), fill=colour)

icon = im.resize((256, 256), Image.LANCZOS)
icon.save(out / "commander-256.png")
sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
icon.save(out / "commander.ico", sizes=[(s, s) for s in sizes], bitmap_format="png")
print("wrote", out / "commander.ico", out / "commander-256.png")
