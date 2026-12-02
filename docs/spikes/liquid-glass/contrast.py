#!/usr/bin/env python3
"""WCAG contrast of the text and the five agent states on the ground each capture shows.

Usage: python3 -I contrast.py shots/*.png. Each capture has a `.colours` file beside it that the
spike writes: background, foreground, needs you, running, done, error, idle. The pane ground is
read in the empty lower half and the bar's at its empty right end, so only the glass, the
backdrop and the cell's own alpha make them. Text is drawn opaque, so its colour is the theme's.
"""

import sys
from collections import Counter

from PIL import Image

NAMES = ["text", "needs you", "running", "done", "error", "idle"]


def linear(rgb):
    def one(c):
        c /= 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return [one(c) for c in rgb]


def luminance(rgb):
    r, g, b = linear(rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b):
    high, low = sorted((luminance(a), luminance(b)), reverse=True)
    return (high + 0.05) / (low + 0.05)


def rgb(hex6):
    return tuple(int(hex6[i : i + 2], 16) for i in (0, 2, 4))


def ground(image, box):
    pixels = [image.getpixel((x, y)) for x in range(box[0], box[2], 7) for y in range(box[1], box[3], 7)]
    return Counter(pixels).most_common(1)[0][0]


def lowest(colours, on):
    return min((contrast(c, on), name) for c, name in zip(colours, NAMES))


print("| Capture | Pane ground | Lowest on pane | Bar ground | Lowest state on bar |")
print("| --- | --- | --- | --- | --- |")
for path in sys.argv[1:]:
    image = Image.open(path).convert("RGB")
    width, height = image.size
    colours = [rgb(c) for c in open(path + ".colours").read().split()[1:]]
    pane = ground(image, (width // 2, height // 2, width - 40, height - 40))
    bar = ground(image, (width - 70, 20, width - 30, 50))
    ratio, name = lowest(colours, pane)
    bar_ratio, bar_name = lowest(colours[1:], bar)
    hexes = ["#%02x%02x%02x" % g for g in (pane, bar)]
    flag = lambda r: "" if r >= 4.5 else " ✗"
    print(
        f"| `{path.split('/')[-1][:-4]}` | `{hexes[0]}` | {ratio:.2f} {name}{flag(ratio)} "
        f"| `{hexes[1]}` | {bar_ratio:.2f} {bar_name}{flag(bar_ratio)} |"
    )
