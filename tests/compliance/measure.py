#!/usr/bin/env python3
"""Count coding-rulebook breaches that can be counted (docs/coding-rulebook.md §1).

Usage:
  measure.py                  one "<measure> <count>" line per measure
  measure.py --list <measure> the places behind one count (file:line: text)
  measure.py --explain        what each measure counts, and its rule
  --root <dir>                measure another tree (the self-test does)

Production code only, unless a measure says otherwise: items under `#[cfg(test)]`,
`tests.rs` files and each crate's `tests/` folder are test code. Comments never count,
and code words are not looked for inside strings.

Some measures can be answered in place, with a comment that gives the reason:
`§14 allowed: <why>` (a string that only looks like a protocol word), `§7 allowed: <why>`
(a sleep inside a poll, or one that polling cannot replace) and `§4 allowed: <why>` (a
decision by another party's words), on the same line or in the comment just above it;
`§22 allowed: <why>` (a function of 61 to 100 lines) in the comments and attributes just above the function.
"""
import bisect
import os
import re
import sys

from collections import namedtuple

# code: comments and the insides of strings blanked. literals: (offset, text) of each string.
Source = namedtuple("Source", "path raw lines code literals starts tests")

RAW_STRING = re.compile(r'(?:br|cr|r)(#*)"')
CHAR = re.compile(r"b?'(\\(x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^\\'\n])'")


def blank(text):
    return re.sub(r"[^\n]", " ", text)


def comment_end(raw, i):
    """The end of the comment that starts at i; block comments nest in Rust."""
    if raw.startswith("//", i):
        end = raw.find("\n", i)
        return len(raw) if end < 0 else end
    depth, j = 1, i + 2
    while j < len(raw) and depth:
        if raw.startswith("/*", j):
            depth, j = depth + 1, j + 2
        elif raw.startswith("*/", j):
            depth, j = depth - 1, j + 2
        else:
            j += 1
    return j


def string_at(raw, i):
    """(start of the text, end of the text, end of the literal) if a string starts at i."""
    inside_word = i > 0 and (raw[i - 1].isalnum() or raw[i - 1] == "_")
    m = None if inside_word else RAW_STRING.match(raw, i)
    if m:
        close = raw.find('"' + m.group(1), m.end())
        close = len(raw) if close < 0 else close
        return m.end(), close, close + 1 + len(m.group(1))
    if raw[i] != '"':
        return None
    j = i + 1
    while j < len(raw) and raw[j] != '"':
        j += 2 if raw[j] == "\\" else 1
    return i + 1, j, j + 1


def lex(raw):
    """Blank comments and the insides of strings; offsets and lines stay as they were."""
    out, literals, i = [], [], 0
    while i < len(raw):
        if raw.startswith(("//", "/*"), i):
            end = comment_end(raw, i)
            out.append(blank(raw[i:end]))
        elif found := string_at(raw, i):
            start, stop, end = found
            literals.append((i, raw[start:stop]))
            out.append(raw[i:start] + blank(raw[start:stop]) + raw[stop:end])
        elif m := CHAR.match(raw, i):
            end = m.end()
            out.append("'" + " " * (end - i - 2) + "'")
        else:
            end = i + 1
            out.append(raw[i])
        i = end
    return "".join(out)[: len(raw)], literals


def closing(code, i, pair="{}"):
    """The offset just after the bracket that closes the one at i."""
    depth = 0
    for j in range(i, len(code)):
        depth += (code[j] == pair[0]) - (code[j] == pair[1])
        if depth == 0:
            return j + 1
    return len(code)


def test_spans(path, code):
    """The (start, end) offsets of test code."""
    parts = path.split("/")
    if parts[-1] == "tests.rs" or "src" not in parts and parts[-1] != "build.rs" or "tests" in parts[:-1]:
        return [(0, len(code))]
    spans = []
    for m in re.finditer(r"#\[cfg\(test\)\]", code):
        body = re.compile(r"[{;]").search(code, m.end())
        if body:
            end = closing(code, body.start()) if body.group() == "{" else body.end()
            spans.append((m.start(), end))
    return spans


class Tree:
    """The files of one repository, read once."""

    def __init__(self, root):
        self.root = root
        self.rust = [self.source(p) for p in self.files("crates", (".rs",))]

    def files(self, top, endings):
        out = []
        for folder, dirs, names in os.walk(os.path.join(self.root, top)):
            dirs[:] = sorted(d for d in dirs if d not in ("target", "out", "vendor", "__pycache__"))
            out += [os.path.relpath(os.path.join(folder, n), self.root) for n in sorted(names) if n.endswith(endings)]
        return out

    def read(self, path):
        with open(os.path.join(self.root, path), encoding="utf-8") as f:
            return f.read()

    def source(self, path):
        raw = self.read(path)
        code, literals = lex(raw)
        starts = [0] + [m.end() for m in re.finditer("\n", raw)]
        return Source(path, raw, raw.split("\n"), code, literals, starts, test_spans(path, code))

    def production(self):
        """The sources that are not test code from end to end."""
        return [s for s in self.rust if (0, len(s.code)) not in s.tests]


def line_of(s, offset):
    return bisect.bisect_right(s.starts, offset) - 1


def place(s, offset):
    n = line_of(s, offset)
    return f"{s.path}:{n + 1}: {s.lines[n].strip()}"


def in_tests(s, offset):
    return any(a <= offset < b for a, b in s.tests)


def noted(lines, n, mark):
    """Whether line n, or the comment block just above it, carries the mark."""
    return mark in lines[n] or any(mark in line for line in comments_above(lines, n))


def comments_above(lines, n):
    """The comment and attribute lines just above line n, nearest first (`#` is a shell comment)."""
    out = []
    while n > 0 and lines[n - 1].strip().startswith(("//", "#")):
        n -= 1
        out.append(lines[n])
    return out


def within(path, *owners):
    """Whether the path is one of the owner modules (`x` is x.rs or anything in x/)."""
    return any(path == o + ".rs" or path.startswith(o + "/") for o in owners)


def grep(tree, rx, owners=(), tests=False):
    """Places in the code (never in comments or strings), outside the owner modules."""
    hits = []
    for s in tree.rust:
        if within(s.path, *owners):
            continue
        hits += [place(s, m.start()) for m in re.finditer(rx, s.code, re.M) if tests or not in_tests(s, m.start())]
    return hits


# The owners named in docs/architecture.md.
PROTOCOL_WRITER = "crates/magplay/src/protocol"
VOCABULARY = ("crates/magplay-core/src/command", "crates/magplay-core/src/error")
LOG = "crates/magplay-core/src/log"

# PLAN §4. A command, event, field, value, error code or key name added there is added here.
WORDS = set("""
magplay/1
open play pause toggle seek step rate loop audio overlay keys window close quit
hello ok error opened position state key closed
cmd event id path title start_tc frame seconds tc frames value on channels map volume mute own fullscreen size
protocol version backend software code message fps duration_s width height timecode stream channel layout_name mods
mix lr vulkan gl playing paused ended shift ctrl alt
not_found unreadable no_video decode_failed bad_command bad_value no_device no_gpu no_display
Up Down Left Right PageUp PageDown Home End Enter Esc Tab Backspace Delete Insert Space
F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12
""".split())


def protocol_literals(tree):
    """A string that is a protocol word, or JSON text that holds one in quotes."""
    hits = []
    for s in tree.rust:
        if within(s.path, *VOCABULARY):
            continue
        for offset, text in s.literals:
            words = {text, *re.findall(r'"([^"]*)"', text.replace('\\"', '"'))}
            if words & WORDS and not in_tests(s, offset) and not noted(s.lines, line_of(s, offset), "§14 allowed:"):
                hits.append(place(s, offset))
    return hits


def functions(s):
    """(offset, name, parameters, body start, end) of each production function with a body."""
    for m in re.finditer(r"\bfn\s+(\w+)", s.code):
        if in_tests(s, m.start()):
            continue
        # The parameters open at the first bracket outside the generics (`<F: Fn(u8)>`).
        i, angle = m.end(), 0
        while i < len(s.code) and (s.code[i] != "(" or angle > 0):
            angle += (s.code[i] == "<") - (s.code[i] == ">" and s.code[i - 1] != "-")
            i += 1
        params_end = closing(s.code, i, "()")
        body = re.compile(r"[{;]").search(s.code, params_end)
        has_body = body and body.group() == "{"
        yield m.start(), m.group(1), s.code[i:params_end], closing(s.code, body.start()) if has_body else None


def long_functions(tree, limit):
    """Functions over the limit. Over 60 and up to 100 lines, a `§22 allowed:` reason just
    above the function excuses one (owner, PLAN §11, Q21)."""
    hits = []
    for s in tree.production():
        for start, name, _, end in functions(s):
            first = line_of(s, start)
            n = line_of(s, end - 1) - first + 1 if end else 0
            # The reason sits above the function's first line, attributes and docs included.
            head = first - next((k for k in range(first, -1, -1) if not s.lines[k].strip().startswith("pub")), first)
            excused = n <= 100 and any("§22 allowed:" in c for c in comments_above(s.lines, first - head))
            if n > limit and not excused:
                hits.append(f"{s.path}:{first + 1}: fn {name} ({n} lines)")
    return hits


def bool_parameters(tree):
    rx = re.compile(r":\s*(&\s*(mut\s+)?|Option<\s*)?bool\b")
    return [place(s, start) + f" [{name}]" for s in tree.production() for start, name, params, _ in functions(s)
            for _ in rx.finditer(params)]


def long_files(tree):
    paths = tree.files("crates", (".rs", ".wgsl")) + tree.files("tests", (".sh", ".py")) + tree.files("fixtures", (".sh", ".py"))
    counts = [(p, len(tree.read(p).splitlines())) for p in paths]
    return [f"{p}: {n} lines" for p, n in counts if n > 800]


def ignored_results(tree):
    """`let _ =`, or a statement that ends in `.ok();`, with no comment on it or above it."""
    hits = []
    for s in tree.production():
        for m in re.finditer(r"\blet _ =|\.ok\(\);", s.code):
            n = line_of(s, m.start())
            statement = s.code[max(s.code.rfind(c, 0, m.start()) for c in ";{}") + 1: m.start()]
            kept = m.group().startswith(".ok") and re.search(r"=|\breturn\b", statement)
            above = n > 0 and s.lines[n - 1].strip().startswith("//")
            if not (kept or above or "//" in s.lines[n] or in_tests(s, m.start())):
                hits.append(place(s, m.start()))
    return hits


def fixed_sleeps(tree):
    """Sleeps in Rust tests and in the scripts under tests/ and fixtures/."""
    hits = [place(s, m.start()) for s in tree.rust for m in re.finditer(r"\bsleep\(", s.code)
            if in_tests(s, m.start()) and not noted(s.lines, line_of(s, m.start()), "§7 allowed:")]
    for p in tree.files("tests", (".sh", ".py")) + tree.files("fixtures", (".sh", ".py")):
        lines = tree.read(p).splitlines()
        hits += [f"{p}:{n + 1}: {text.strip()}" for n, text in enumerate(lines)
                 if re.search(r"(^|;|\bdo\b|&&|\|\|)\s*(sleep\s+[\d.$\"]|time\.sleep\()", text)
                 and not noted(lines, n, "§7 allowed:")]
    return hits


# A comment that carries history: a test, a finding, a date, a report (rulebook §6). The
# why stays in the comment; what happened and when is PLAN §11's and the reports'.
HISTORY = re.compile(r"(?i)hardware[- ]test|\bretest\b|\baudit\b|\bthe stick\b|\bon the stick\b|\bM\d'?s? (test|finding|targets)|"
                     r"\bfinding \d|\b\d{1,2} (January|February|March|April|May|June|July|August|September|October|November|December) 20\d\d|"
                     r"\(20\d\d-\d\d-\d\d|\bperf\b|\btest session\b|\bcloud session\b")


def dated_comments(tree):
    """Comments (`//` and `//!`, tests included) that tell history instead of why."""
    hits = []
    for s in tree.rust:
        for n, line in enumerate(s.lines):
            comment = line.split("//", 1)[1] if "//" in line and line.lstrip().startswith("//") else ""
            if comment and HISTORY.search(comment):
                hits.append(f"{s.path}:{n + 1}: {line.strip()}")
    return hits


def modules_without_docs(tree):
    return [f"{s.path}: no //! module doc" for s in tree.production() if not s.raw.lstrip().startswith("//!")]


def modules_without_unit_tests(tree):
    hits = []
    for s in tree.production():
        n = len(s.lines) - 1
        if n > 100 and not re.search(r"#\[test\]|#\[cfg\(test\)\]\s*mod\s+\w+\s*;", s.code):
            hits.append(f"{s.path}: {n} lines, no unit test")
    return hits


def unexplained_suppressions(tree):
    """An `#[allow]` or `#[expect]` with no reason (§1)."""
    hits = []
    for s in tree.rust:
        for m in re.finditer(r"#!?\[\s*(?:allow|expect)\s*(?=\()", s.code):
            args = s.code[m.end(): closing(s.code, m.end(), "()")]
            if not re.search(r"\breason\s*=", args):
                hits.append(place(s, m.start()))
    return hits


READS = re.compile(r"\b(read_to_string|read_dir|metadata|symlink_metadata|read_link|canonicalize|read_line|read_to_end)\("
                   r"|\b(File::open|fs::read|format::input)\(|\.lines\(\)")
SWALLOWED = re.compile(r"\.(unwrap_or_default\(\)|unwrap_or\(|unwrap_or_else\((?!\s*\|[^|]*\|\s*panic!)|ok\(\)|flatten\(\))"
                       r"|(map_while|filter_map)\(Result::ok\)|\bErr\(_\)")


def read_errors_as_defaults(tree):
    """A read whose error becomes a value (empty, off, not there) in the same statement, with
    no comment on it or just above it saying why (§4). Statements are followed across lines."""
    hits = []
    for s in tree.production():
        for m in READS.finditer(s.code):
            end = s.code.find(";", m.end())
            statement = s.code[m.end(): end if end >= 0 else len(s.code)][:400]
            n = line_of(s, m.start())
            said = "//" in s.lines[n] or comments_above(s.lines, n)
            if SWALLOWED.search(statement) and not in_tests(s, m.start()) and not said:
                hits.append(place(s, m.start()))
    return hits


# Our own words, for people, compared to decide something (§4). Errors' words are counted
# by error_text_matches. Another party's words may be decided by, with `§4 allowed:`.
TEXT_DECISION = (r"\b(why|said|title|status|note|summary|label|answer|reason|name)\b[\w.()&]*?"
                 r"(\.(starts_with|ends_with|contains|strip_prefix|strip_suffix)\(|\s*[!=]=\s*\")")


def text_decisions(tree):
    return [h for s in tree.production() for h in grep_one(s, TEXT_DECISION) if not noted(s.lines, int(h.split(":")[1]) - 1, "§4 allowed:")]


def grep_one(s, rx):
    return [place(s, m.start()) for m in re.finditer(rx, s.code, re.M) if not in_tests(s, m.start())]


ERROR_TEXT = (r"\b(e|err|error|message|msg)\b[\w.()&]*\.(contains|starts_with|ends_with|strip_prefix|strip_suffix)\("
              r"|\.to_string\(\)\.(contains|starts_with|ends_with)\("
              r"|\b(message|msg)\b(\(\)|\.as_str\(\))*\s*[!=]=\s*\"")

MEASURES = {
    # name: (rule, explanation, function returning the list of places)
    "functions_over_100_lines": ("§22", "functions longer than 100 lines", lambda t: long_functions(t, 100)),
    "functions_over_60_lines": ("§22", "functions longer than 60 lines", lambda t: long_functions(t, 60)),
    "files_over_800_lines": ("§22", "source, shader, test and script files over 800 lines", long_files),
    "unwrap_calls": ("§4", "`.unwrap()` in production code", lambda t: grep(t, r"\.unwrap\(\)")),
    "unsafe_outside_sys": ("§10", "`unsafe` outside modules named `sys`",
                           lambda t: [h for h in grep(t, r"\bunsafe\b") if not re.search(r"/sys(\.rs:|/)", h.split(" ")[0])]),
    "bool_parameters": ("§3", "`bool` parameters of functions", bool_parameters),
    "global_statics": ("§23", "`static` items and `thread_local!` outside the log module",
                       lambda t: grep(t, r"^[ \t]*(pub(\([^)]*\))?\s+)?static\s|\bthread_local!", (LOG,))),
    "prints_in_libraries": ("§9", "printing in `magplay-core` or `magplay-view` outside the log module",
                            lambda t: [h for h in grep(t, r"\b(e?println|e?print|dbg)!|\bstderr\(\)", (LOG,))
                                       if not h.startswith("crates/magplay/")]),
    "stdout_writers": ("§9", "standard output used outside the protocol writer",
                       lambda t: grep(t, r"\b(println|print)!|\bstdout\(\)", (PROTOCOL_WRITER,))),
    "protocol_literals": ("§14", "protocol words as strings outside the protocol's types", protocol_literals),
    "error_text_matches": ("§4", "errors matched by their text, tests included",
                           lambda t: grep(t, ERROR_TEXT, tests=True)),
    "ignored_results": ("§4", "`let _ =` or `.ok();` with no comment saying why", ignored_results),
    "fixed_sleeps_in_tests": ("§7", "fixed sleeps in tests and test scripts (poll instead)", fixed_sleeps),
    "modules_without_docs": ("§6", "modules without a `//!` doc", modules_without_docs),
    "dated_comments": ("§6", "comments that tell history (a test, a finding, a date, a report) instead of why", dated_comments),
    "programs_started": ("§10", "external programs started (`Command::new`, `process::Command`): MagPlay starts none",
                         lambda t: grep(t, r"\bprocess::Command\b|\bCommand::new\(", tests=True)),
    "modules_without_unit_tests": ("§7", "modules over 100 lines with no unit test", modules_without_unit_tests),
    "read_errors_as_defaults": ("§4", "a read whose error becomes a default, with no comment saying why",
                                read_errors_as_defaults),
    "text_decisions": ("§4", "our own words for people (a title, a status, a note) compared to decide something",
                       text_decisions),
    "unexplained_suppressions": ("§1", "`#[allow]` or `#[expect]` without a reason", unexplained_suppressions),
}


def main():
    args = sys.argv[1:]
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    if args[:1] == ["--root"]:
        root, args = args[1], args[2:]
    if args == ["--explain"]:
        for name, (rule, text, _) in MEASURES.items():
            print(f"{name:28} {rule:5} {text}")
        return
    if args and (len(args) != 2 or args[0] != "--list" or args[1] not in MEASURES):
        sys.exit("usage: measure.py [--root <dir>] [--list <measure> | --explain]")
    tree = Tree(os.path.abspath(root))
    if not tree.rust:
        sys.exit(f"measure: no Rust files under {tree.root}/crates")
    for name in args[1:] or MEASURES:
        hits = MEASURES[name][2](tree)
        print("\n".join(hits) if args else f"{name} {len(hits)}")


if __name__ == "__main__":
    main()
