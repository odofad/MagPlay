#!/usr/bin/env python3
"""Hostile host lines against a headless MagPlay (the audit of 24 December 2026): numbers at
their limits, nonsense timecodes, paths that are not files, FFmpeg's protocols, a huge
title, deep JSON. Every case must end with exit 0, no error line in the log, and only the
expected events; a hang is a failure.

    tests/hostile-lines.py BINARY FIXTURES_FOLDER
"""

import json
import subprocess
import sys

BIN, FIX = sys.argv[1], sys.argv[2]
CLIP = f"{FIX}/25-g25.mp4"
OPEN = f'{{"cmd":"open","path":"{CLIP}"}}'


def run(lines, timeout=10.0):
    p = subprocess.Popen([BIN, "--headless"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    text = "\n".join([*lines, '{"cmd":"quit"}', ""]).encode()
    try:
        out, err = p.communicate(text, timeout=timeout)
    except subprocess.TimeoutExpired:
        p.kill()
        p.communicate()
        return None, "", ""
    return p.returncode, out.decode(errors="replace"), err.decode(errors="replace")


# name: (lines, the error codes and events expected after hello, in order; "*" for any run of position/state)
CASES = {
    "frame numbers at the limits": ([OPEN, '{"cmd":"seek","frame":18446744073709551615}', '{"cmd":"seek","frame":-1}',
                                     '{"cmd":"step","frames":1000000000000000000}', '{"cmd":"step","frames":-1000000000000000000}'],
                                    ["opened", "*", "bad_value", "*"]),
    "seconds beyond the clip": ([OPEN, '{"cmd":"seek","seconds":1e308}', '{"cmd":"seek","seconds":-1}'],
                                ["opened", "*", "bad_value", "bad_value"]),
    "timecodes that are not": ([OPEN, '{"cmd":"seek","tc":"99:99:99:99"}', '{"cmd":"seek","tc":"::::"}', '{"cmd":"seek","tc":"ab:cd:ef:gh"}'],
                               ["opened", "*", "bad_value", "bad_value", "bad_value"]),
    "rates that are not speeds": ([OPEN, '{"cmd":"rate","value":1e9}', '{"cmd":"rate","value":0.5}', '{"cmd":"rate","value":16}', '{"cmd":"rate","value":-4}'],
                                  ["opened", "*", "bad_value", "bad_value", "bad_value", "bad_value"]),
    "window sizes": (['{"cmd":"window","size":"0x0"}', '{"cmd":"window","size":"1x1"}', '{"cmd":"window","size":"100000x100000"}',
                      '{"cmd":"window","size":"4294967295x4294967295"}', '{"cmd":"window","size":"-1x-1"}'],
                     ["bad_value", "bad_value", "bad_value"]),
    "paths that are not files": (['{"cmd":"open","path":""}', '{"cmd":"open","path":"/"}', '{"cmd":"open","path":"/dev/null"}',
                                  '{"cmd":"open","path":"/dev/zero"}', '{"cmd":"open","path":"\\u0000x"}'],
                                 ["not_found", "unreadable", "unreadable", "unreadable", "unreadable"]),
    "ffmpeg protocols": ([f'{{"cmd":"open","path":"http://127.0.0.1:9/x.mp4"}}', f'{{"cmd":"open","path":"concat:{CLIP}|{CLIP}"}}',
                          f'{{"cmd":"open","path":"subfile,,start,0,end,1000,,:{CLIP}"}}', '{"cmd":"open","path":"pipe:0"}',
                          f'{{"cmd":"open","path":"file:{CLIP}"}}'],
                         ["not_found"] * 5),
    "audio out of range": ([f'{{"cmd":"open","path":"{FIX}/ch8.mp4"}}', '{"cmd":"audio","channels":[999]}', '{"cmd":"audio","channels":[-1]}',
                            '{"cmd":"audio","volume":1e300}', '{"cmd":"audio","volume":-1}'],
                           ["opened", "*", "bad_value", "bad_value", "bad_value", "bad_value"]),
    "a huge title": ([f'{{"cmd":"open","path":"{CLIP}","title":"{"W" * 60000}"}}', '{"cmd":"overlay","on":true,"title":"' + "x" * 60000 + '"}'],
                     ["opened", "*"]),
    "start_tc that will not do": ([f'{{"cmd":"open","path":"{FIX}/colour-none.mp4","start_tc":"zz:zz:zz:zz"}}',
                                   f'{{"cmd":"open","path":"{FIX}/colour-none.mp4","start_tc":"23:59:59:24"}}'],
                                  ["bad_value", "opened", "*"]),
    "thousands of keys": (['{"cmd":"keys","own":[' + ",".join(['"a"'] * 5000) + "]}"], []),
    "json too deep": (['{"cmd":"open","path":' + "[" * 2000 + "]" * 2000 + "}"], ["bad_command"]),
    "lines that are not commands": (["", "   ", "null", "[]", '"x"', '{"cmd":null}', '{"cmd":123}'], ["bad_command"] * 7),
    "commands missing their field": (['{"cmd":"open"}', '{"cmd":"seek"}', '{"cmd":"seek","frame":1,"seconds":2}'], ["bad_value"] * 3),
    "numbers beyond f64": (['{"cmd":"rate","value":1e999}', '{"cmd":"seek","frame":1e999}', '{"cmd":"step","frames":99999999999999999999999}'],
                           ["bad_command", "bad_command", "bad_value"]),
    "commands with no clip": (['{"cmd":"loop","on":true}', '{"cmd":"toggle"}', '{"cmd":"step","frames":1}', '{"cmd":"rate","value":2}',
                               '{"cmd":"close"}', '{"cmd":"close"}'],
                              ["bad_value", "bad_value", "bad_value", "closed", "closed"]),
}


def summary(out):
    """The events after hello, errors as their code, runs of position and state as "*"."""
    names = []
    for line in out.splitlines():
        e = json.loads(line)
        name = e.get("code") if e["event"] == "error" else e["event"]
        if name in ("hello", "ok"):
            continue
        if name in ("position", "state"):
            name = "*"
        if name == "*" and names and names[-1] == "*":
            continue
        names.append(name)
    return names


def matches(got, want):
    """`want` is `got` with each "*" standing for one or no run of position/state."""
    got = [g for g in got]
    want_fixed = [w for w in want if w != "*"]
    got_fixed = [g for g in got if g != "*"]
    return got_fixed == want_fixed


def main():
    failed = 0
    for name, (lines, want) in CASES.items():
        code, out, err = run(lines)
        got = summary(out) if code is not None else ["HUNG"]
        errors = [l for l in err.splitlines() if "  ERROR  " in l or "panicked" in l]
        ok = code == 0 and not errors and matches(got, want)
        print(f"{'ok  ' if ok else 'FAIL'} {name}: exit {code}, {got}")
        for e in errors[:3]:
            print("      ", e[:160])
        failed += not ok
    if failed:
        print(f"hostile-lines: {failed} cases failed", file=sys.stderr)
        return 1
    print(f"hostile-lines: {len(CASES)} cases, every one answered and none ended MagPlay")
    return 0


if __name__ == "__main__":
    sys.exit(main())
