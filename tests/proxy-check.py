#!/usr/bin/env python3
"""Checks a proxy against docs/proxy-spec.md, rule by rule, with ffprobe.

    tests/proxy-check.py [--type 320p|hq] [--source FILE] PROXY...

One line per rule and file: `ok` or `FAIL`, the rule's number first, then why. Exit 1 when
any rule fails, 2 when a file cannot be read. Rules the sheet marks as not checkable here
(closed GOPs) are not listed. With --source, the proxy's shape is checked against the
source's displayed shape (V3) and the frame counts are compared (V7, reported).
"""

import argparse
import json
import math
import subprocess
import sys
from fractions import Fraction

PROBE = ["ffprobe", "-v", "error", "-of", "json"]


def probe(path, *args):
    out = subprocess.run([*PROBE, *args, path], capture_output=True, text=True, check=False)
    if out.returncode != 0:
        raise OSError(out.stderr.strip() or f"ffprobe failed on {path}")
    return json.loads(out.stdout)


def first_box(path):
    """The order of the top-level MP4 boxes, up to `mdat`: faststart puts `moov` before it."""
    order = []
    with open(path, "rb") as f:
        while True:
            head = f.read(8)
            if len(head) < 8:
                return order
            size = int.from_bytes(head[:4], "big")
            kind = head[4:8].decode("latin-1")
            order.append(kind)
            if kind == "mdat" or size == 0:
                return order
            if size == 1:
                size = int.from_bytes(f.read(8), "big") - 8
            f.seek(size - 8, 1)


def frac(text):
    num, den = text.split("/")
    return Fraction(int(num), int(den))


def displayed_shape(path):
    """The source's displayed width over height, and its frame count."""
    info = probe(path, "-show_streams", "-select_streams", "v:0")
    v = info["streams"][0]
    sar = v.get("sample_aspect_ratio", "1:1")
    if sar in ("0:1", "N/A", ""):
        sar = "1:1"
    num, den = (int(x) for x in sar.split(":"))
    return Fraction(v["width"] * num, v["height"] * den), v.get("nb_frames")


def check(path, kind, source=None):
    """Yields (rule, ok, why) for the file."""
    info = probe(path, "-show_format", "-show_streams")
    streams = info["streams"]
    fmt = info["format"]
    video = [s for s in streams if s["codec_type"] == "video"]
    audio = [s for s in streams if s["codec_type"] == "audio"]
    # A `tmcd` timecode track is a data stream ffmpeg writes with `-timecode`; it is allowed.
    others = [s for s in streams if s["codec_type"] not in ("video", "audio") and s.get("codec_tag_string") != "tmcd"]

    # C1 container
    names = fmt.get("format_name", "")
    yield "C1", "mp4" in names.split(","), f"container {names}"
    boxes = first_box(path)
    moov_first = "moov" in boxes and ("mdat" not in boxes or boxes.index("moov") < boxes.index("mdat"))
    yield "C2", moov_first, "boxes " + " ".join(boxes[:4])
    yield "C3", len(video) == 1 and streams and streams[0]["codec_type"] == "video" and not others, \
        f"{len(video)} video, {len(audio)} audio, {len(others)} other streams; first is " + \
        (streams[0]["codec_type"] if streams else "none")
    if len(video) != 1:
        return
    v = video[0]

    # V1 codec and pixels
    codec, pix = v.get("codec_name"), v.get("pix_fmt")
    if kind == "320p":
        yield "V1", codec == "h264" and pix == "yuv420p", f"{codec} {pix}"
        yield "V2", v.get("height") == 320, f"{v.get('width')}x{v.get('height')}"
    else:
        good = (("h264", "yuv420p"), ("hevc", "yuv420p"), ("hevc", "yuv420p10le"))
        yield "V1", (codec, pix) in good, f"{codec} {pix}"
        yield "V2", True, f"{v.get('width')}x{v.get('height')} (hq: the source's displayed size)"
    w, h = v.get("width", 1), v.get("height", 1)
    sar = v.get("sample_aspect_ratio", "1:1")
    yield "V3", w % 2 == 0 and h % 2 == 0 and sar in ("1:1", "0:1", "N/A"), f"{w}x{h}, sample aspect {sar}"
    if source:
        shape, source_frames = displayed_shape(source)
        # Even widths round the shape by up to a pixel: one pixel of width is the tolerance.
        off = abs(Fraction(w, h) - shape) * h
        yield "V3s", off <= 1, f"shape {w}:{h} against the source's displayed {shape.numerator}:{shape.denominator} " \
            f"({w}x{h} for a displayed width of {float(shape * h):.1f})"

    # V4 constant frame rate, exact
    fps, avg = frac(v["r_frame_rate"]), frac(v.get("avg_frame_rate", "0/1"))
    tb = frac(v["time_base"])
    per_frame = (1 / fps) / tb
    yield "V4", fps == avg and per_frame.denominator == 1, \
        f"rate {fps} (average {avg}), time base {tb}: {float(per_frame):g} units a frame"
    yield "V5", v.get("field_order", "progressive") == "progressive", f"field order {v.get('field_order', 'progressive')}"

    # V6 keyframes, from the packets (no decoding)
    packets = probe(path, "-select_streams", "v:0", "-show_entries", "packet=pts,flags")["packets"]
    pts = sorted(int(p["pts"]) for p in packets if "pts" in p)
    keys = [i for i, p in enumerate(packets) if p.get("flags", "").startswith("K")]
    gaps = [b - a for a, b in zip(keys, keys[1:])] + [len(packets) - keys[-1]] if keys else []
    most = max(gaps) if gaps else 0
    allowed = math.ceil(fps)
    yield "V6", bool(keys) and keys[0] == 0 and most <= allowed, \
        f"longest run between keyframes {most} frames, allowed {allowed}" + ("" if keys and keys[0] == 0 else "; first packet not a keyframe")
    steps = {b - a for a, b in zip(pts, pts[1:])}
    yield "V4b", steps <= {int(per_frame)}, f"frame times step by {sorted(steps)[:4]} (one is constant frame rate)"
    yield "V7", int(v.get("nb_frames", 0)) == len(packets) > 0, f"{v.get('nb_frames', 'no')} frames in the index, {len(packets)} packets"
    if source and source_frames:
        same = int(source_frames) == len(packets)
        yield "V7s", True, f"{len(packets)} frames, the source {source_frames}" + ("" if same else " (a gap filled, or frames lost: Magvault logs both counts)")
    start = Fraction(v.get("start_time", "0"))
    yield "V8", start == 0, f"video starts at {float(start):g} s"

    # V9 colour tags
    tags = {k: v.get(k, "unknown") for k in ("color_space", "color_primaries", "color_transfer", "color_range")}
    yield "V9", all(t not in ("unknown", "") for t in tags.values()) and tags["color_range"] == "tv", \
        " ".join(f"{k.split('_')[1]} {t}" for k, t in tags.items()) + ("" if tags["color_range"] == "tv" else " (the range must be tv)")

    # A1 audio: AAC, one channel a stream, one sample rate, from 0
    bad = [f"stream {s['index']}: {s.get('codec_name')} {s.get('channels')} ch" for s in audio
           if s.get("codec_name") != "aac" or s.get("channels") != 1]
    rates = {s.get("sample_rate") for s in audio}
    yield "A1", not bad, f"{len(audio)} mono AAC streams" if not bad else "; ".join(bad)
    yield "A2", len(rates) <= 1, f"sample rate {', '.join(sorted(rates)) or 'none'}"
    starts = [Fraction(s.get("start_time", "0")) for s in audio]
    yield "A3", all(abs(s) <= Fraction(1) / fps for s in starts), "audio starts at " + ", ".join(f"{float(s):g}" for s in starts) + " s"
    vdur = Fraction(v.get("duration", "0"))
    adur = [Fraction(s.get("duration", "0")) for s in audio]
    yield "A4", all(abs(d - vdur) <= 2 / fps for d in adur), f"video {float(vdur):g} s, audio " + ", ".join(f"{float(d):g}" for d in adur) + " s"

    # T1 timecode: reported, never a failure
    tc = v.get("tags", {}).get("timecode") or fmt.get("tags", {}).get("timecode")
    yield "T1", True, f"timecode {tc}" if tc else "no timecode tag (the source had none, or it was not carried)"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    ap.add_argument("--type", choices=("320p", "hq"), default="320p")
    ap.add_argument("--source", help="the source the proxy was made from: its displayed shape and frame count are compared")
    ap.add_argument("files", nargs="+")
    args = ap.parse_args()
    failed = False
    for path in args.files:
        try:
            for rule, ok, why in check(path, args.type, args.source):
                print(f"{'ok  ' if ok else 'FAIL'} {rule:<4} {path}: {why}")
                failed |= not ok
        except (OSError, KeyError, ValueError) as e:
            print(f"FAIL      {path}: cannot read it: {e}")
            return 2
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
