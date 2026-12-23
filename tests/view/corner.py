#!/usr/bin/env python3
"""The mean brightness of the window's top-left corner in a screenshot (build plan M3.6).

    corner.py TREE.json SHOT.ppm

TREE is `swaymsg -t get_tree`; SHOT a screenshot of the whole output (`grim -t ppm`). Prints
one whole number, 0 to 255: the mean of the samples in the square 8 to 48 pixels in from the
window's top-left corner, where the overlay's text block sits. With the overlay drawn over a
light bar, the corner is darker than without it.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bars import read_ppm, windows  # noqa: E402

FROM, TO = 8, 48


def main():
    tree, shot = sys.argv[1:3]
    found = list(windows(json.load(open(tree))))
    if len(found) != 1:
        print(f"corner.py: {len(found)} windows with the app id magplay", file=sys.stderr)
        return 1
    rect, inner = found[0]["rect"], found[0]["window_rect"]
    x0, y0 = rect["x"] + inner["x"], rect["y"] + inner["y"]
    width, _, pixels = read_ppm(shot)
    total, count = 0, 0
    for y in range(y0 + FROM, y0 + TO):
        for x in range(x0 + FROM, x0 + TO):
            at = (y * width + x) * 3
            total += sum(pixels[at:at + 3])
            count += 3
    print(round(total / count))
    return 0


if __name__ == "__main__":
    sys.exit(main())
