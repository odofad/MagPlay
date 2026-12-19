#!/usr/bin/env python3
"""Check the test clips against their manifest (build plan M0.5).

Usage: check.py <folder> [short]     every clip, or only the fast suite's

The other tests trust the manifest, so nothing here comes from the script that makes the
clips: the files are read with ffprobe, decoded with ffmpeg, and compared with what the
manifest says. Every frame's block code, flash and time, every keyframe, every channel's
tone and every beep are looked at.
"""
import array
import concurrent.futures
import hashlib
import json
import math
import os
import re
import subprocess
import sys
from fractions import Fraction

TIMEOUT_S = 120
AUDIO_RATE = 48000
TAGS = {"bt709": ("bt709",) * 3, "bt601": ("smpte170m",) * 3, "none": (None,) * 3}
RANGES = {"limited": "tv", "full": "pc", None: None}


class Wrong(Exception):
    """A clip that is not what the manifest says."""


def expect(what, got, want):
    if got != want:
        raise Wrong(f"{what}: the manifest says {want}, the file has {got}")


def run(*args):
    return subprocess.run(args, capture_output=True, timeout=TIMEOUT_S, env={**os.environ, "LC_ALL": "C"}, check=False)


def decode(path, *args):
    """What ffmpeg writes to standard output for one file."""
    done = run("ffmpeg", "-v", "error", "-nostdin", "-threads", "2", "-i", path, *args, "-")
    if done.returncode or done.stderr:
        raise Wrong(f"ffmpeg: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout


def read_manifest(folder):
    """The clips, as dictionaries. A key that may repeat (`audio`) is a list."""
    with open(os.path.join(folder, "manifest.txt"), encoding="utf-8") as f:
        head, *blocks = f.read().strip().split("\n\n")
    if head.split("\n")[0] != "format: magplay-fixtures/1":
        raise Wrong("the manifest's first line is not its format")
    clips = []
    for block in blocks:
        clip = {"audio": []}
        for key, value in (line.split(": ", 1) for line in block.split("\n")):
            if key == "audio":
                clip[key].append(value)
            elif key in clip:
                raise Wrong(f"{clip['clip']}: {key} is in the manifest twice")
            else:
                clip[key] = value
        clips.append(clip)
    return clips


def probe(path):
    done = run("ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", path)
    return json.loads(done.stdout) if done.returncode == 0 else None


def check_headers(clip, streams):
    video = next(s for s in streams if s["codec_type"] == "video")
    for what, key in (("codec", "codec_name"), ("pixels", "pix_fmt"), ("rate", "r_frame_rate"), ("frames", "nb_frames")):
        expect(what, video[key], clip[what])
    expect("average rate", video["avg_frame_rate"], clip["rate"])
    expect("size", f"{video['width']}x{video['height']}", clip["size"])
    matrix, _, levels = clip["colour"].partition(" ")
    tags = tuple(video.get(k) for k in ("color_space", "color_primaries", "color_transfer"))
    expect("colour tags", tags, TAGS[matrix])
    expect("colour range", video.get("color_range"), RANGES[levels or None])
    expect("timecode", video.get("tags", {}).get("timecode", "none"), clip["timecode"])
    sound = [s for s in streams if s["codec_type"] == "audio"]
    expect("audio streams", [s["channel_layout"] for s in sound], [a.split()[0] for a in clip["audio"]])
    expect("audio", {(s["codec_name"], s["sample_rate"]) for s in sound} or None,
           {("aac", str(AUDIO_RATE))} if sound else None)


def check_packets(clip, path):
    """Every frame's time is exact, and the keyframes are where the GOP puts them."""
    out = run("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=time_base:packet=pts,flags",
              "-of", "json", path).stdout
    found = json.loads(out)
    base, rate = Fraction(found["streams"][0]["time_base"]), Fraction(clip["rate"])
    packets = sorted((int(p["pts"]), "K" in p["flags"]) for p in found["packets"])
    frames, gop = int(clip["frames"]), int(clip["gop"])
    expect("frame times", [pts * base for pts, _ in packets], [n / rate for n in range(frames)])
    expect("keyframes", [n for n, (_, key) in enumerate(packets) if key], list(range(0, frames, gop)))


def read_code(squares):
    """The frame number in a block code, from the brightness of its 16 squares."""
    white, black = squares[0], squares[1]
    if white - black < 150:
        raise Wrong(f"block code: the first two squares are {white} and {black}, not white and black")
    bits = []
    for level in squares:
        share = (level - black) / (white - black)
        if 0.25 < share < 0.75:
            raise Wrong(f"block code: a square is neither white nor black: {list(squares)}")
        bits.append(int(share > 0.5))
    if sum(bits[2:]) % 2:
        raise Wrong(f"block code: the parity is wrong: {bits}")
    return int("".join(map(str, bits[2:15])), 2)


def check_pictures(clip, path):
    """Frame N, counted as decoded, shows the number N, and the white frames are the flashes."""
    x, y, size = map(int, clip["code"].split())
    graph = (f"split[a][b];[a]crop={16 * size}:{size}:{x}:{y},scale=16:1:flags=area,format=gray[c];"
             "[b]crop=64:64:iw-64:0,scale=1:1:flags=area,format=gray[d];[c][d]hstack")
    data = decode(path, "-map", "0:v", "-vf", graph, "-fps_mode", "passthrough", "-f", "rawvideo")
    rows = [data[i: i + 17] for i in range(0, len(data), 17)]
    expect("numbers in the pictures", [read_code(r[:16]) for r in rows], list(range(int(clip["frames"]))))
    expect("flashes", [n for n, r in enumerate(rows) if r[16] > 225], [int(n) for n in clip["flash"].split()])


def check_bars(clip, path):
    """The middle of each bar, through the conversion its tags ask for (none: BT.709 limited)."""
    size, *colours = clip["bars"].split()
    w, h = map(int, size.split("x"))
    assume = "in_color_matrix=bt709:in_range=tv:" if clip["colour"] == "none" else ""
    data = decode(path, "-map", "0:v", "-vf", f"select=eq(n\\,10),scale={assume}out_range=pc:flags=accurate_rnd+full_chroma_int,"
                  f"format=rgb24,crop={w * len(colours)}:{h}:0:0", "-frames:v", "1", "-f", "rawvideo")
    for i, colour in enumerate(colours):
        at = (h // 2 * w * len(colours) + i * w + w // 2) * 3
        got, want = data[at: at + 3], bytes.fromhex(colour)
        if max(abs(a - b) for a, b in zip(got, want)) > 4:
            raise Wrong(f"bar {i + 1}: the manifest says {colour}, the file has {got.hex().upper()}")


def strength(samples, hz):
    """The amplitude of one frequency in the samples."""
    step = 2 * math.pi * hz / AUDIO_RATE
    re_, im = (sum(s * f(i * step) for i, s in enumerate(samples)) for f in (math.cos, math.sin))
    return 2 * math.hypot(re_, im) / len(samples) / 32768


def check_sound(clip, path):
    """Each channel has its own tone and no other, and a beep on every whole second."""
    every = [int(hz) for a in clip["audio"] for hz in a.split()[1:]]
    seconds = math.ceil(int(clip["frames"]) / Fraction(clip["rate"]))
    for stream, line in enumerate(clip["audio"]):
        tones = [int(hz) for hz in line.split()[1:]]
        data = array.array("h", decode(path, "-map", f"0:a:{stream}", "-f", "s16le"))
        for c, hz in enumerate(tones):
            where = f"stream {stream + 1}, channel {c + 1}"
            samples = data[c:: len(tones)]
            # A tenth of a second, half a second in: every tone fits a whole number of times.
            quiet = samples[AUDIO_RATE // 2: AUDIO_RATE // 2 + AUDIO_RATE // 10]
            heard = [f for f in sorted(set(every)) if strength(quiet, f) > 0.02]
            expect(f"tone of {where}", heard, [hz])
            loud = [i for i, s in enumerate(samples) if abs(s) > 0.3 * 32768]
            starts = [i for k, i in enumerate(loud) if k == 0 or i - loud[k - 1] > AUDIO_RATE // 2]
            want = [] if hz == 160 else list(range(seconds))
            expect(f"beeps of {where}, in seconds", [round(i / AUDIO_RATE) for i in starts], want)
            late = max((abs(i / AUDIO_RATE - round(i / AUDIO_RATE)) for i in starts), default=0)
            if late > 0.005:
                raise Wrong(f"{where}: a beep is {late * 1000:.1f} ms off its second")


def check_broken(clip, path, found):
    streams = (found or {}).get("streams", [])
    kinds = {s["codec_type"] for s in streams}
    if "error" in clip:
        actual = "unreadable" if not streams else "no_video" if "video" not in kinds else "none"
        expect("error", actual, clip["error"])
        return
    video = next(s for s in streams if s["codec_type"] == "video")
    expect("frames in the index", video["nb_frames"], clip["frames"])
    out = run("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pos,size", "-of", "csv=p=0", path)
    whole = [p for p in out.stdout.decode().split() if sum(map(int, p.split(",")[:2])) <= os.path.getsize(path)]
    expect("whole video packets", len(whole), int(clip["packets"]))
    if "damaged" in clip and not run("ffmpeg", "-v", "error", "-nostdin", "-i", path, "-map", "0:v", "-f", "null", "-").stderr:
        raise Wrong("the damaged packet decodes without an error")


def check(folder, clip):
    """What is wrong with one clip, or None."""
    path = os.path.join(folder, clip["clip"])
    try:
        with open(path, "rb") as f:
            expect("sha256", hashlib.sha256(f.read()).hexdigest(), clip["sha256"])
        found = probe(path)
        if clip["clip"].startswith("broken-"):
            check_broken(clip, path, found)
            return None
        if not found:
            raise Wrong("ffprobe cannot read it")
        check_headers(clip, found["streams"])
        check_packets(clip, path)
        check_pictures(clip, path)
        if "bars" in clip:
            check_bars(clip, path)
        check_sound(clip, path)
    except (Wrong, OSError, KeyError, subprocess.TimeoutExpired) as e:
        text = re.sub(r"\s+", " ", f"{type(e).__name__}: {e}")
        return f"{clip['clip']}: {text[:600]}"
    return None


def main():
    if len(sys.argv) not in (2, 3) or sys.argv[2:] not in ([], ["short"]):
        sys.exit("usage: check.py <folder> [short]")
    folder = sys.argv[1]
    try:
        clips = read_manifest(folder)
    except (OSError, Wrong) as e:
        sys.exit(f"fixtures: {e}: run fixtures/make.sh")
    listed = {c["clip"] for c in clips} | {"manifest.txt"}
    wrong = [f"{name}: not in the manifest" for name in sorted(set(os.listdir(folder)) - listed)]
    if sys.argv[2:]:
        clips = [c for c in clips if c["set"] == "short"]
    with concurrent.futures.ProcessPoolExecutor() as pool:
        wrong += [w for w in pool.map(check, [folder] * len(clips), clips) if w]
    if wrong or not clips:
        sys.exit("\n  ".join(["fixtures: not what the manifest says:", *(wrong or ["no clips"])]))
    print(f"fixtures: {len(clips)} files are what the manifest says")


if __name__ == "__main__":
    main()
