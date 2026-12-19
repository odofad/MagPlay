#!/usr/bin/env python3
"""The Owners table and the compliance baseline name the same checks (coding rulebook §2).

Fails, naming each case, when:
- a measure in tests/compliance-baseline.txt is not in docs/architecture.md, in the Owners
  table or under "Checks with no single owner" (a check no one can find);
- the document names a measure that does not exist (a check that was never built);
- the document names a test (test `name`) that no `fn name(` defines (renamed or removed).

Run by tests/compliance.sh. Usage: owners.py [--root <dir>]
"""
import os
import re
import sys

HEADING = "## Owners: where each thing lives"


def read(root, *path):
    with open(os.path.join(root, *path), encoding="utf-8") as f:
        return f.read()


def test_names(root):
    names = set()
    for folder, _, files in os.walk(os.path.join(root, "crates")):
        for f in files:
            if f.endswith(".rs"):
                names.update(re.findall(r"\bfn (\w+)\s*\(", read(folder, f)))
    return names


def problems(text, measures, fns):
    named = set(re.findall(r"\bmeasure `(\w+)`", text))
    tests = set(re.findall(r"\btest `(\w+)`", text))
    return ([f"measure {m} is in the baseline but not in docs/architecture.md" for m in sorted(measures - named)]
            + [f"docs/architecture.md names measure {m}, which does not exist" for m in sorted(named - measures)]
            + [f"docs/architecture.md names test {t}, which no `fn {t}(` defines" for t in sorted(tests - fns)])


def main():
    root = sys.argv[2] if sys.argv[1:2] == ["--root"] else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    doc = read(root, "docs", "architecture.md")
    if HEADING not in doc:
        sys.exit(f"owners: docs/architecture.md has no {HEADING!r} section")
    lines = read(root, "tests", "compliance-baseline.txt").splitlines()
    measures = {line.split()[0] for line in lines if line.strip() and not line.startswith("#")}
    found = problems(doc[doc.index(HEADING):], measures, test_names(root))
    if found:
        sys.exit("\n  ".join(["owners: docs/architecture.md and the checks disagree:", *found]))


if __name__ == "__main__":
    main()
