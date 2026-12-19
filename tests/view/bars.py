#!/usr/bin/env python3
"""Checks the colour bars in a screenshot of MagPlay's window (build plan M1.8).

    bars.py TREE.json SHOT.ppm MANIFEST CLIP

TREE is `swaymsg -t get_tree`; SHOT a screenshot of the whole output (`grim -t ppm`). The
window is found by its app id, the picture by letterboxing the clip's size into it, and the
middle of each bar is compared with the RGB the manifest gives it.
"""

import json
import sys

WITHIN = 8  # codes: lossy coding, chroma shared by two pixels, and filtering


def windows(node):
    if node.get("app_id") == "magplay":
        yield node
    for child in node.get("nodes", []) + node.get("floating_nodes", []):
        yield from windows(child)


def read_ppm(path):
    data = open(path, "rb").read()
    fields, at = [], 0
    while len(fields) < 4:
        while data[at:at + 1].isspace():
            at += 1
        end = at
        while not data[end:end + 1].isspace():
            end += 1
        fields.append(data[at:end])
        at = end
    assert fields[0] == b"P6" and fields[3] == b"255", "not an 8-bit P6 file"
    return int(fields[1]), int(fields[2]), data[at + 1:]


def clip_values(manifest, name):
    values, inside = {}, False
    for line in open(manifest):
        if line.startswith("clip: "):
            inside = line.strip() == f"clip: {name}"
        elif inside and ": " in line:
            key, value = line.strip().split(": ", 1)
            values[key] = value
    return values


def main():
    tree, shot, manifest, clip = sys.argv[1:5]
    found = list(windows(json.load(open(tree))))
    if len(found) != 1:
        print(f"FAIL  {clip}: {len(found)} windows with the app id magplay")
        return 1
    rect, inner = found[0]["rect"], found[0]["window_rect"]
    x0, y0, ww, wh = rect["x"] + inner["x"], rect["y"] + inner["y"], inner["width"], inner["height"]
    width, _, pixels = read_ppm(shot)
    values = clip_values(manifest, clip)
    pw, ph = (int(v) for v in values["size"].split("x"))
    scale = min(ww / pw, wh / ph)
    left, top = x0 + (ww - pw * scale) / 2, y0 + (wh - ph * scale) / 2
    size, *bars = values["bars"].split()
    bw, bh = (int(v) for v in size.split("x"))
    failed = 0
    for i, hex_rgb in enumerate(bars):
        want = [int(hex_rgb[k:k + 2], 16) for k in (0, 2, 4)]
        x, y = int(left + (i * bw + bw / 2) * scale), int(top + bh / 2 * scale)
        at = (y * width + x) * 3
        got = list(pixels[at:at + 3])
        if any(abs(g - w) > WITHIN for g, w in zip(got, want)):
            print(f"FAIL  {clip}: bar {hex_rgb} at ({x}, {y}) is {bytes(got).hex().upper()}")
            failed += 1
    if not failed:
        print(f"ok    {clip}: all {len(bars)} bars within {WITHIN} codes")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
