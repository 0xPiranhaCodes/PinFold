#!/usr/bin/env python3
"""Refuses a capture that holds anything but the test window over the spike's backdrop.

Usage: python3 -I check.py REGION.png WINDOW.png. Exits 1 if another window came between.
The window capture (-l) holds only the test window, so every glyph pixel of it must be in the
region capture, and the empty pane over a one-colour backdrop must be one colour.
"""

import sys

from PIL import Image

region = Image.open(sys.argv[1]).convert("RGB")
# The window capture keeps the alpha of translucent cells: lay it on the backdrop, which the
# region capture shows in its rounded corner.
window = Image.open(sys.argv[2]).convert("RGBA")
backdrop = Image.new("RGBA", window.size, region.getpixel((2, 2)) + (255,))
window = Image.alpha_composite(backdrop, window).convert("RGB")
if region.size != window.size:
    sys.exit(f"sizes differ: {region.size} {window.size}")
glyphs = misses = 0
for x in range(40, 800, 2):
    for y in range(150, 650, 2):
        a = window.getpixel((x, y))
        # Glyph cores only: edges blend into a ground the window capture draws differently.
        if sum(a) > 600:
            glyphs += 1
            b = region.getpixel((x, y))
            misses += sum(abs(i - j) for i, j in zip(a, b)) > 150
ground = [region.getpixel((x, y)) for x in range(300, 1400, 50) for y in range(800, 1800, 50)]
ground += [region.getpixel((x, y)) for x in range(900, 1450, 25) for y in range(150, 650, 25)]
spread = max(max(c[i] for c in ground) - min(c[i] for c in ground) for i in range(3))
if glyphs == 0 or misses > glyphs // 50 or spread > 24:
    sys.exit(f"refused: {misses} of {glyphs} glyph pixels differ, ground spread {spread}")
