#!/usr/bin/env python3
"""Runs the contract transcripts (testing guidelines §7) against a magplay binary.

A transcript `NAME.in` is the lines a host sends, one a line; `@FIXTURES@` stands for the
fixtures' folder. MagPlay runs with `--headless`, the test switch; a first line
`# args: ...` gives other switches in its place. A line `# wait: NAME` holds the lines after
it until MagPlay has written an event named NAME, or an error with that code (for what
MagPlay says on its own, such as `decode_failed`). The reference copy `NAME.ref`
holds MagPlay's exit code, the lines it writes to standard output and the lines it writes
to its log, with what varies by machine or by wording marked:

- `hello`: `version` is `<version>`, `backend` is `<backend>` (vulkan or gl), `software` is
  `<bool>`; checked for shape, not value.
- `error`: `message` is `<message>`; errors are matched by `code`, never by text (§3).
- the log's time is `<time>`, and the version in its first line `<version>`.

    check.py BINARY FIXTURES TRANSCRIPTS [--update]

With `--update` the reference copies are written from what the binary does, never by hand.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

TIMEOUT_S = 20
WAIT_S = 10
LOG_TIME = re.compile(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z  ")
LOG_VERSION = re.compile(r"\bmagplay \S+ started$")


def mark_event(line: str, fixtures: str) -> str:
    try:
        event = json.loads(line)
    except json.JSONDecodeError:
        return "NOT JSON: " + line
    if not isinstance(event, dict):
        return "NOT AN OBJECT: " + line
    if event.get("event") == "hello":
        version, backend, software = event.get("version"), event.get("backend"), event.get("software")
        event["version"] = "<version>" if isinstance(version, str) and version else f"BAD VERSION {version!r}"
        event["backend"] = "<backend>" if backend in ("vulkan", "gl") else f"BAD BACKEND {backend!r}"
        event["software"] = "<bool>" if isinstance(software, bool) else f"BAD SOFTWARE {software!r}"
    if event.get("event") == "error" and isinstance(event.get("message"), str):
        event["message"] = "<message>"
    return json.dumps(event, ensure_ascii=False).replace(fixtures, "@FIXTURES@")


def waited_for(line: str, name: str) -> bool:
    """Whether `line` is the event, or the error code, a `# wait:` line names."""
    try:
        event = json.loads(line)
    except json.JSONDecodeError:
        return False
    return isinstance(event, dict) and name in (event.get("event"), event.get("code"))


def drive(process: subprocess.Popen, lines: list, fixtures: str) -> list:
    """Sends the lines, holding at each `# wait:` until the event comes; the stdout lines."""
    import selectors
    import time
    out = []
    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ)

    def read_until(wanted, deadline):
        while time.monotonic() < deadline:
            if not selector.select(timeout=max(0.0, deadline - time.monotonic())):
                break
            line = process.stdout.readline()
            if not line:
                break
            text = line.decode(errors="replace").rstrip("\n")
            out.append(text)
            if wanted is not None and waited_for(text, wanted):
                return
        if wanted is not None:
            out.append(f"WAITED {WAIT_S} S FOR {wanted}: NOT SEEN")

    # MagPlay plays on the real clock, so the lines between two waits go in one write: on a
    # busy machine no time is lost between them on this side.
    together = []

    def send():
        process.stdin.write("".join(together).encode())
        process.stdin.flush()
        together.clear()

    for line in lines:
        if line.startswith("# wait:"):
            send()
            read_until(line[len("# wait:"):].strip(), time.monotonic() + WAIT_S)
        else:
            together.append(line.replace("@FIXTURES@", fixtures) + "\n")
    send()
    process.stdin.close()
    read_until(None, time.monotonic() + TIMEOUT_S)
    return out


def run_one(binary: str, fixtures: str, transcript: Path) -> str:
    lines = transcript.read_text().splitlines()
    args = ["--headless"]
    if lines and lines[0].startswith("# args:"):
        args = lines.pop(0)[len("# args:"):].split()
    with tempfile.TemporaryDirectory() as state:
        # No HOME, so the log goes to XDG_STATE_HOME; no Wayland session, so a transcript
        # without --headless meets no_display wherever it runs.
        env = {k: v for k, v in os.environ.items() if k not in ("HOME", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR")}
        env["XDG_STATE_HOME"] = state
        # Unbuffered, so a line is read as soon as MagPlay writes it and none waits behind it.
        process = subprocess.Popen([binary, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   stderr=subprocess.DEVNULL, env=env, bufsize=0)
        try:
            stdout = drive(process, lines, fixtures)
            exit_line = f"# exit {process.wait(timeout=TIMEOUT_S)}"
        except (subprocess.TimeoutExpired, BrokenPipeError):
            process.kill()
            process.wait()
            exit_line, stdout = f"# exit: over {TIMEOUT_S} s, hung", []
        logs = sorted(Path(state).glob("magplay/logs/*"))
        log = [LOG_VERSION.sub("magplay <version> started", LOG_TIME.sub("<time>  ", l))
               for f in logs for l in f.read_text().splitlines()]
    out = [exit_line, "# stdout"]
    out += [mark_event(l, fixtures) for l in stdout]
    out += ["# log"]
    out += [l.replace(fixtures, "@FIXTURES@") for l in log]
    return "\n".join(out) + "\n"


def main() -> int:
    if len(sys.argv) not in (4, 5) or (len(sys.argv) == 5 and sys.argv[4] != "--update"):
        print(__doc__.strip().splitlines()[-3].strip(), file=sys.stderr)
        return 2
    binary, fixtures, folder = sys.argv[1], str(Path(sys.argv[2]).resolve()), Path(sys.argv[3])
    update = len(sys.argv) == 5
    transcripts = sorted(folder.glob("*.in"))
    failed = 0
    for transcript in transcripts:
        reference = transcript.with_suffix(".ref")
        got = run_one(binary, fixtures, transcript)
        if update:
            if not reference.exists() or reference.read_text() != got:
                reference.write_text(got)
                print(f"updated {reference.name}")
        elif not reference.exists():
            print(f"FAIL {transcript.stem}: no reference copy; run with --update", file=sys.stderr)
            failed += 1
        elif reference.read_text() != got:
            print(f"FAIL {transcript.stem}: MagPlay answered differently", file=sys.stderr)
            with tempfile.NamedTemporaryFile("w", suffix=".got", delete=False) as f:
                f.write(got)
            subprocess.run(["diff", "-u", str(reference), f.name], check=False)
            os.unlink(f.name)
            failed += 1
    for reference in sorted(folder.glob("*.ref")):
        if not reference.with_suffix(".in").exists():
            print(f"FAIL {reference.stem}: a reference copy with no transcript", file=sys.stderr)
            failed += 1
    print(f"{len(transcripts) - failed} of {len(transcripts)} transcripts as their reference")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
