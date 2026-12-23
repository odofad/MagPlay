#!/usr/bin/env python3
"""Checks docs/protocol.md against the contract transcripts (build plan M5.4).

Every fenced block ```transcript NAME in the doc holds lines `→ …` (the host's, from
NAME.in) and `← …` (MagPlay's, from NAME.ref's stdout section). Each must be a line of
that file, word for word, and the `←` lines of one block must come in the reference's
order. Every command name the code knows, every event name and every error code of the
doc's tables must appear in some transcript (the `key` event excepted: keys need a window,
which transcripts have not), so the doc describes nothing that is not checked.

    protocol-doc.py DOC TRANSCRIPTS COMMAND_MOD
"""

import re
import sys
from pathlib import Path

NO_TRANSCRIPT = {"key"}  # a window's event; said in the doc, checked in tests/view/sway.sh
NOT_HEADLESS = {"no_gpu", "no_device"}  # in tests/view/sway.sh and on the stick


def blocks(text: str):
    for match in re.finditer(r"^```transcript (\S+)\n(.*?)^```", text, re.M | re.S):
        yield match.group(1), match.group(2).splitlines()


def stdout_lines(ref: Path):
    lines, inside = [], False
    for line in ref.read_text().splitlines():
        if line == "# stdout":
            inside = True
        elif line == "# log":
            inside = False
        elif inside:
            lines.append(line)
    return lines


def main() -> int:
    doc, folder, command_mod = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    text = doc.read_text()
    failed = 0

    def fail(why):
        nonlocal failed
        failed += 1
        print(f"FAIL  {why}", file=sys.stderr)

    seen_transcripts = set()
    for name, lines in blocks(text):
        inp, ref = folder / f"{name}.in", folder / f"{name}.ref"
        if not inp.exists() or not ref.exists():
            fail(f"{name}: no such transcript")
            continue
        seen_transcripts.add(name)
        sent = inp.read_text().splitlines()
        answered = stdout_lines(ref)
        at = 0
        for line in lines:
            if line.startswith("→ "):
                if line[2:] not in sent:
                    fail(f"{name}: the host's line is not in {inp.name}: {line[2:]}")
            elif line.startswith("← "):
                try:
                    at = answered.index(line[2:], at) + 1
                except ValueError:
                    fail(f"{name}: MagPlay's line is not in {ref.name} after the one before: {line[2:]}")
            else:
                fail(f"{name}: a line that is neither → nor ←: {line}")
    # Every command, event and error code in the doc's tables is in some transcript.
    everything = "".join(p.read_text() for p in folder.glob("*.in")) + "".join(
        p.read_text() for p in folder.glob("*.ref")
    )
    commands = re.search(r"const COMMAND_NAMES[^=]*=\s*&?\[(.*?)\]", command_mod.read_text(), re.S)
    if not commands:
        fail("COMMAND_NAMES not found in the command module")
        return 1
    for command in re.findall(r'"(\w+)"', commands.group(1)):
        if f'"cmd":"{command}"' not in everything:
            fail(f"the command {command} is in no transcript")
        if f"`{command}`" not in text:
            fail(f"the command {command} is not in the doc")
    events_section = text[text.index("## 3. Events"):text.index("## 4. Error codes")]
    events = re.findall(r"^\| `(\w+)`(?: / `(\w+)`)? \|", events_section, re.M)
    for pair in events:
        for event in filter(None, pair):
            if event in NO_TRANSCRIPT:
                continue
            if f'"event": "{event}"' not in everything:
                fail(f"the event {event} is in no transcript")
    codes_line = re.search(r"^Stable: (.*?)\. A host", text, re.M)
    for code in re.findall(r"`(\w+)`", codes_line.group(1) if codes_line else ""):
        if code in NOT_HEADLESS:
            continue
        if f'"code": "{code}"' not in everything:
            fail(f"the error code {code} is in no transcript")
    if failed:
        print(f"protocol-doc: {failed} checks failed", file=sys.stderr)
        return 1
    print(f"protocol-doc: {doc} agrees with {len(seen_transcripts)} transcripts")
    return 0


if __name__ == "__main__":
    sys.exit(main())
