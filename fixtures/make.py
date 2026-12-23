#!/usr/bin/env python3
"""Make MagPlay's test clips and their manifest (testing guidelines §5, PLAN §5).

Usage: make.py <folder>, run by fixtures/make.sh. The clips are made in a temporary folder
beside it, which takes its place once all of them are done: a run that fails leaves the old
clips as they were.

What a clip carries:
- its frame number, as text and as the block code: 16 squares in a row, white for 1 and black
  for 0. They are 1, 0, then 13 bits of the frame number (highest first), then a parity bit
  that makes the number of white squares among the last 14 even. The manifest says where;
- one tone per audio channel, all the time, at the frequency in the manifest;
- a white picture on the frame nearest each whole second, and a beep of 50 ms that starts on
  that second.

The same machine and FFmpeg give the same files, byte for byte: one encoder thread per clip,
and no dates or version strings from FFmpeg.
"""
import concurrent.futures
import hashlib
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from fractions import Fraction

FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
FORMAT = "magplay-fixtures/1"
TIMEOUT_S = 240
BLOCK = 24
AUDIO_RATE = 48000
BEEP_HZ, BEEP_S = 3000, 0.05
# Twelve tones, as many as mono12.mp4's channels; whole tenths of a second fit each.
TONES = (440, 620, 830, 1070, 1330, 1610, 1910, 2230, 2470, 2690, 350, 530)
# AAC keeps only the lowest 280 Hz or so of a low-frequency channel: no beep there, and a low tone.
LFE_TONE = 160
LAYOUTS = {2: "stereo", 4: "4.0", 8: "7.1"}
LFE_CHANNEL = {"7.1": 4}
BARS = ("BFBFBF", "BFBF00", "00BFBF", "00BF00", "BF00BF", "BF0000", "0000BF", "000000")
X264 = ("libx264", "-preset", "veryfast", "-crf", "23", "-sc_threshold", "0", "-threads", "1")
X265 = ("libx265", "-preset", "veryfast", "-crf", "23", "-tag:v", "hvc1")


@dataclass(frozen=True)
class Clip:
    """One clip. The defaults are a Magvault 320p proxy of 25 fps footage (PLAN §11)."""

    name: str
    holds: str
    rate: Fraction = Fraction(25)
    frames: int = 150
    gop: int = 25
    codec: str = "h264"
    size: tuple = (568, 320)
    pixels: str = "yuv420p"
    colour: str = "bt709"  # the tags in the file: bt709, bt601 or none
    full_range: bool = False
    bars: bool = False
    timecode: str = ""
    audio: tuple = (2,)  # the channels of each stream
    short: bool = False

    @property
    def code(self):
        """Where the block code is: left, top, size of a square."""
        return 16, self.size[1] - 40, BLOCK

    def flashes(self):
        """The frame nearest each whole second."""
        seconds = range(int(self.frames / self.rate) + 1)
        return [n for n in (round(s * self.rate) for s in seconds) if n < self.frames]


def rate_clips():
    """Every rate at a GOP of 1, of one second rounded up, and of 250 (PLAN §5)."""
    rates = (("2397", Fraction(24000, 1001), "01:00:00:00"), ("25", Fraction(25), "10:00:00:00"),
             ("2997", Fraction(30000, 1001), "00:08:58;00"), ("50", Fraction(50), ""),
             ("5994", Fraction(60000, 1001), "00:08:58;00"))
    for label, rate, timecode in rates:
        second = -(-rate.numerator // rate.denominator)
        for gop in (1, second, 250):
            yield Clip(f"{label}-g{gop}.mp4", f"{float(rate):.5g} fps, a keyframe every {gop}", rate=rate, gop=gop,
                       frames=300 if gop == 250 else 6 * second, timecode=timecode,
                       short=gop == second and label in ("25", "2997"))


CLIPS = [
    *rate_clips(),
    Clip("ch4.mp4", "one stream of 4 channels", audio=(4,)),
    Clip("ch8.mp4", "one stream of 8 channels; AAC keeps only low sound in the fourth (LFE)", audio=(8,)),
    Clip("mono4.mp4", "4 mono streams, as many cameras record", audio=(1,) * 4),
    Clip("mono8.mp4", "8 mono streams: a proxy of an 8-channel camera since Magvault's D54", audio=(1,) * 8),
    Clip("mono12.mp4", "12 mono streams, more than any proxy today", audio=(1,) * 12),
    Clip("silent.mp4", "no audio stream", audio=()),
    Clip("colour-bt709.mp4", "bars, tagged BT.709", bars=True),
    Clip("colour-bt601.mp4", "bars, tagged BT.601", bars=True, colour="bt601"),
    Clip("colour-none.mp4", "bars, BT.709 limited range with no tags", bars=True, colour="none"),
    Clip("colour-full.mp4", "bars, tagged BT.709 and full range", bars=True, full_range=True),
    Clip("four-three.mp4", "a 4:3 picture", size=(426, 320)),
    Clip("hq-hevc8.mp4", "an HQ proxy: HEVC, 8 bits", codec="hevc", size=(1920, 1080), frames=75),
    Clip("hq-hevc10.mp4", "an HQ proxy: HEVC, 10 bits, with bars", codec="hevc", size=(1920, 1080), frames=75,
         pixels="yuv420p10le", bars=True),
    Clip("sync.mp4", "a minute for the sync test", rate=Fraction(30000, 1001), gop=30, frames=1830),
]


def run(*args):
    """Run a program; its output, or an exception that says what failed."""
    done = subprocess.run(args, capture_output=True, timeout=TIMEOUT_S, env={**os.environ, "LC_ALL": "C"}, check=False)
    if done.returncode:
        raise RuntimeError(f"{' '.join(args)}\n{done.stderr.decode(errors='replace')}")
    return done.stdout.decode()


def ffmpeg(*args):
    run("ffmpeg", "-v", "error", "-nostdin", "-y", *args)


def choose(values, n="X"):
    """An FFmpeg expression: the n-th of the values."""
    return "+".join(f"{v}*eq({n},{i})" for i, v in enumerate(values) if v) or "0"


def code_strip():
    """The block code, one pixel per square: frame N gives its own squares."""
    bit = "mod(floor(N/pow(2,14-X)),2)"
    parity = "+".join(f"mod(floor(N/{2 ** k}),2)" for k in range(13))
    lum = f"if(eq(X,0),1,if(eq(X,1),0,if(lt(X,15),{bit},mod({parity},2))))"
    return f"geq=lum='16+219*({lum})':cb=128:cr=128,scale={16 * BLOCK}:{BLOCK}:flags=neighbor"


def picture(clip):
    """The filter graph of the video."""
    (w, h), r = clip.size, f"{clip.rate.numerator}/{clip.rate.denominator}"
    matrix = "bt601" if clip.colour == "bt601" else "bt709"
    levels = "pc" if clip.full_range else "tv"
    if clip.bars:
        r_g_b = [choose([int(bar[i: i + 2], 16) for bar in BARS]) for i in (0, 2, 4)]
        back = (f"color=black:s=8x1:r={r},format=gbrp,geq=r='{r_g_b[0]}':g='{r_g_b[1]}':b='{r_g_b[2]}',"
                f"scale={w}:{bars_height(clip)}:flags=neighbor,pad={w}:{h}:0:0:color=0x404040,"
                f"scale=out_color_matrix={matrix}:out_range={levels}:flags=accurate_rnd+full_chroma_int")
    else:
        back = f"testsrc2=s={w}x{h}:r={r}"
    second = f"{clip.rate.denominator}/{clip.rate.numerator}"
    flash = f"eq(n,round(round(n*{second})/({second})))"
    tags = {"bt709": "bt709:color_primaries=bt709:color_trc=bt709",
            "bt601": "smpte170m:color_primaries=smpte170m:color_trc=smpte170m",
            "none": "unknown:color_primaries=unknown:color_trc=unknown"}[clip.colour]
    tagged_range = "unknown" if clip.colour == "none" else levels
    x, y, _ = clip.code
    return (f"{back},format={clip.pixels},setparams=range={levels},"
            f"drawbox=c=white:t=fill:enable='{flash}',"
            f"drawtext=fontfile={FONT}:fontsize={h // 5}:fontcolor=white:box=1:boxcolor=black:boxborderw=8:"
            f"text='%{{n}}':x=(w-tw)/2:y=(h-th)/2[back];"
            f"color=black:s=16x1:r={r},format=yuv444p,{code_strip()},format={clip.pixels}[code];"
            f"[back][code]overlay={x}:{y}:format={'yuv420p10' if '10' in clip.pixels else 'yuv420'}:shortest=1,"
            f"format={clip.pixels},setparams=range={tagged_range}:colorspace={tags}[v]")


def bars_height(clip):
    return clip.size[1] * 3 // 10


def tones(clip):
    """The tone of each channel, stream by stream."""
    out, flat = [], 0
    for channels in clip.audio:
        lfe = LFE_CHANNEL.get(LAYOUTS.get(channels))
        out.append([LFE_TONE if c + 1 == lfe else TONES[flat + c] for c in range(channels)])
        flat += channels
    return out


def sound(stream):
    """The source of one audio stream: each channel's tone, and the beep on all but a low one."""
    beep = f"+0.5*sin(2*PI*{BEEP_HZ}*mod(t,1))*lt(mod(t,1),{BEEP_S})"
    channels = "|".join(f"0.1*sin(2*PI*{hz}*t)" + ("" if hz == LFE_TONE else beep) for hz in stream)
    return f"aevalsrc='{channels}':c={LAYOUTS.get(len(stream), 'mono')}:s={AUDIO_RATE}"


def make(clip, folder):
    streams = tones(clip)
    graph = [picture(clip)] + [f"{sound(s)}[a{i}]" for i, s in enumerate(streams)]
    maps = ["-map", "[v]"] + [a for i in range(len(streams)) for a in ("-map", f"[a{i}]")]
    gop = ["-g", str(clip.gop), "-keyint_min", str(clip.gop)]
    if clip.codec == "hevc":
        gop += ["-x265-params", "log-level=error:pools=none:frame-threads=1:scenecut=0:open-gop=0:info=0"]
    audio = ["-c:a", "aac"] + [a for i, s in enumerate(streams) for a in (f"-b:a:{i}", f"{48 if len(s) == 1 else 64 * len(s)}k")]
    length = clip.frames / clip.rate
    ffmpeg("-filter_complex_threads", "1", "-filter_complex", ";".join(graph), *maps,
           "-frames:v", str(clip.frames), "-t", f"{float(length):.6f}",
           "-c:v", *(X265 if clip.codec == "hevc" else X264), *gop, *audio,
           *(["-timecode", clip.timecode] if clip.timecode else []),
           "-fflags", "+bitexact", "-flags:v", "+bitexact", "-flags:a", "+bitexact", "-movflags", "+faststart",
           os.path.join(folder, clip.name))


def describe(clip):
    """The manifest's lines for a clip."""
    tags = "none" if clip.colour == "none" else f"{clip.colour} {'full' if clip.full_range else 'limited'}"
    pixels = "yuvj420p" if clip.full_range else clip.pixels  # FFmpeg's own name for full range
    lines = [f"codec: {clip.codec}", f"size: {clip.size[0]}x{clip.size[1]}", f"pixels: {pixels}",
             f"rate: {clip.rate.numerator}/{clip.rate.denominator}", f"frames: {clip.frames}", f"gop: {clip.gop}",
             f"colour: {tags}", f"timecode: {clip.timecode or 'none'}",
             "code: {} {} {}".format(*clip.code), "flash: " + " ".join(map(str, clip.flashes()))]
    if clip.bars:
        lines.append(f"bars: {clip.size[0] // len(BARS)}x{bars_height(clip)} " + " ".join(BARS))
    return lines + [f"audio: {LAYOUTS.get(len(s), 'mono')} " + " ".join(map(str, s)) for s in tones(clip)]


def packets(path):
    """(position, size, whether a keyframe) of the video packets, in file order."""
    rows = run("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pos,size,flags",
               "-of", "csv=p=0", path).split()
    return [(int(pos), int(size), "K" in flags) for size, pos, flags in (r.split(",")[:3] for r in rows)]


def make_broken(folder):
    """The broken files, made from good clips. Returns (name, the manifest's lines) for each."""
    def put(name, data):
        with open(os.path.join(folder, name), "wb") as f:
            f.write(data)

    good = os.path.join(folder, "25-g25.mp4")
    with open(good, "rb") as f:
        data = f.read()
    put("broken-empty.mp4", b"")
    put("broken-not-media.mp4", b"This is a text file, not a video.\n" * 200)
    # With its index at the end, as a file still being written: cut, it has none.
    late = os.path.join(folder, "late.tmp.mp4")
    ffmpeg("-i", good, "-map", "0:v", "-map", "0:a", "-c", "copy", "-fflags", "+bitexact", late)
    with open(late, "rb") as f:
        put("broken-no-index.mp4", f.read()[: len(data) // 2])
    os.remove(late)
    ffmpeg("-i", good, "-map", "0:a", "-c", "copy", "-fflags", "+bitexact", "-movflags", "+faststart",
           os.path.join(folder, "broken-no-video.mp4"))
    # The index is at the front: these open, and go wrong later.
    video = packets(good)
    cut = video[90][0]
    put("broken-cut.mp4", data[:cut])
    hurt = bytearray(data)
    position, size, key = video[60]
    if key:
        raise RuntimeError("broken-damaged.mp4: packet 60 is a keyframe; choose another")
    hurt[position: position + size] = b"\xff" * size
    put("broken-damaged.mp4", hurt)
    return [("broken-empty.mp4", ["holds: nothing, 0 bytes", "error: unreadable"]),
            ("broken-not-media.mp4", ["holds: text", "error: unreadable"]),
            ("broken-no-index.mp4", ["holds: half a file whose index was to come at the end", "error: unreadable"]),
            ("broken-no-video.mp4", ["holds: sound only", "error: no_video"]),
            ("broken-cut.mp4", ["holds: 25-g25.mp4 cut short; its index promises every frame", "frames: 150",
                                "packets: 90"]),
            ("broken-damaged.mp4", ["holds: 25-g25.mp4 with one video packet overwritten", "frames: 150",
                                    "packets: 150", "damaged: 60"])]


def write_manifest(folder, broken):
    version = run("ffmpeg", "-version").split("\n")[0].split(" Copyright")[0]
    lines = [f"format: {FORMAT}", "# Written by fixtures/make.sh. One block per clip; testing guidelines §5 has the keys.",
             f"made_with: {version}", f"beep: {BEEP_HZ} Hz for {round(BEEP_S * 1000)} ms, not on a {LFE_TONE} Hz channel"]
    blocks = [(c.name, "short" if c.short else "full", [f"holds: {c.holds}", *describe(c)]) for c in CLIPS]
    for name, which, text in blocks + [(name, "short", text) for name, text in broken]:
        with open(os.path.join(folder, name), "rb") as f:
            digest = hashlib.sha256(f.read()).hexdigest()
        lines += ["", f"clip: {name}", f"set: {which}", *text, f"sha256: {digest}"]
    with open(os.path.join(folder, "manifest.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: make.py <folder> (run fixtures/make.sh)")
    out = os.path.abspath(sys.argv[1])
    if os.path.exists(out) and not os.path.exists(os.path.join(out, "manifest.txt")):
        sys.exit(f"fixtures: {out} exists and has no manifest: not a folder this script made")
    if not os.path.exists(FONT):
        sys.exit(f"fixtures: {FONT} is missing (package fonts-dejavu-core)")
    work = f"{out}.new-{os.getpid()}"
    os.makedirs(work)
    try:
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            # The longest first, so they do not end up running alone.
            for done in [pool.submit(make, c, work) for c in sorted(CLIPS, key=lambda c: -c.frames * c.size[0] * c.size[1])]:
                done.result()
        write_manifest(work, make_broken(work))
        if os.path.exists(out):
            shutil.rmtree(out)
        os.rename(work, out)
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(f"fixtures: {e}")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    print(f"fixtures: {len(CLIPS)} clips and the broken files in {out}")


if __name__ == "__main__":
    main()
