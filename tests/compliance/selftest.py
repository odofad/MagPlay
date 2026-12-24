#!/usr/bin/env python3
"""The compliance measures find what they should, and nothing else.

Each case is a small tree in a temporary folder. A breach of each kind is planted and must be
counted once, by its own measure; code that only looks like a breach must count nowhere.
Every measure needs a case. Run by tests/compliance.sh.
"""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = "crates/magplay-core/src/"
VIEW = "crates/magplay-view/src/"
BIN = "crates/magplay/src/"
TEST = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n"


def lines(n):
    return "    let x = 1;\n" * n


# measure: breaches as (path, text). Each is counted once by the measure named.
BREACHES = {
    "functions_over_100_lines": [(CORE + "a.rs", "fn long() {\n" + lines(99) + "}\n" + TEST)],
    "functions_over_60_lines": [(CORE + "a.rs", "fn long(\n    a: u8,\n) -> u8 {\n" + lines(57) + "}\n"),
                                (CORE + "a.rs", "// §22 allowed: in the wrong place\n\nfn long() {\n" + lines(60) + "}\n")],
    "functions_over_100_lines + reason": [(CORE + "a.rs", "// §22 allowed: no reason excuses over 100\nfn long() {\n" + lines(99) + "}\n" + TEST)],
    "files_over_800_lines": [(VIEW + "shaders/a.wgsl", "// x\n" * 801), ("tests/a.sh", "true\n" * 801)],
    "unwrap_calls": [(CORE + "a.rs", "fn f() { g().unwrap(); }\n"), (CORE + "a.rs", TEST + "fn f() { g().unwrap(); }\n")],
    "unsafe_outside_sys": [(CORE + "a.rs", "fn f() { unsafe { g() } }\n"), (CORE + "system.rs", "unsafe fn f() {}\n")],
    "bool_parameters": [(CORE + "a.rs", "fn f(a: u8, on: bool) {}\n"), (CORE + "a.rs", "fn f(\n    a: u8,\n    on: Option<bool>,\n) {}\n"),
                        (CORE + "a.rs", "fn f<F: Fn(u8) -> u8>(g: F, on: bool) {}\n")],
    "global_statics": [(CORE + "a.rs", "\n\npub(crate) static A: OnceLock<u8> = OnceLock::new();\n")],
    "prints_in_libraries": [(CORE + "a.rs", "fn f() { eprintln!(\"x\"); }\n"), (VIEW + "a.rs", "fn f() { dbg!(1); }\n")],
    "stdout_writers": [(BIN + "a.rs", "fn f() { println!(\"x\"); }\n"), (BIN + "a.rs", "fn f() { io::stdout().lock(); }\n")],
    "protocol_literals": [(BIN + "a.rs", "fn f() { g(\"bad_command\"); }\n"), (BIN + "a.rs", "fn f() { g(r#\"{\"cmd\":1}\"#); }\n"),
                          (BIN + "a.rs", "fn f() { g(\"{\\\"cmd\\\":1}\"); }\n"), (VIEW + "a.rs", "fn f() { g(\"PageUp\"); }\n")],
    "error_text_matches": [(CORE + "a.rs", "fn f() { if e.to_string().contains(\"x\") {} }\n"),
                           (CORE + "a.rs", "fn f() { if err.message == \"x\" {} }\n"),
                           ("crates/magplay-core/tests/a.rs", "fn f() { error.starts_with(\"x\"); }\n")],
    "ignored_results": [(CORE + "a.rs", "fn f() {\n    let _ = g();\n}\n"), (CORE + "a.rs", "fn f() {\n    g().ok();\n}\n")],
    "fixed_sleeps_in_tests": [("crates/magplay/tests/a.rs", "fn f() { thread::sleep(D); }\n"),
                              (CORE + "a.rs", "#[cfg(test)]\nmod tests {\n    fn f() { sleep(D); }\n}\n"),
                              # §7 allowed: planted text, not a sleep
                              ("tests/a.sh", "x; sleep 1\n"), ("tests/a.py", "time.sleep(1)\n")],
    "modules_without_docs": [(CORE + "a.rs", None)],
    "modules_without_unit_tests": [(CORE + "a.rs", "const A: u8 = 1;\n" * 100)],
    "read_errors_as_defaults": [(CORE + "a.rs", "fn f() {\n    let s = fs::read_to_string(p).unwrap_or_default();\n}\n"),
                                (CORE + "a.rs", "fn f() {\n    let s = read_line(&mut r)\n        .ok();\n}\n"),
                                (BIN + "a.rs", "fn f() {\n    for l in stdin.lines().flatten() {}\n}\n")],
    "text_decisions": [(VIEW + "a.rs", "fn f() {\n    if title.starts_with(\"x\") {}\n}\n"),
                       (CORE + "a.rs", "fn f() {\n    if self.status == \"x\" {}\n}\n"),
                       (CORE + "a.rs", "fn f() {\n    if adapter.name.contains(\"x\") {}\n}\n")],
    "dated_comments": [(CORE + "a.rs", "/// Why (the stick's finding 2 of 24 December 2026).\nfn f() {}\n"),
                       (CORE + "a.rs", TEST.replace("#[test]", "// M3's targets: 4 % of a core\n    #[test]"))],
    "programs_started": [(CORE + "a.rs", "fn f() { std::process::Command::new(\"ffmpeg\"); }\n"),
                         (BIN + "a.rs", TEST.replace("fn t() {}", "fn t() { Command::new(\"x\"); }"))],
    "unexplained_suppressions": [(CORE + "a.rs", "#[allow(dead_code)]\nfn f() {}\n"),
                                 (CORE + "a.rs", "#[expect(\n    dead_code\n)]\nfn f() {}\n")],
}

# A breach that belongs to more than one measure. A name with " + " is a second case of the
# measure before it.
ALSO = {"functions_over_100_lines": {"functions_over_60_lines"},
        "functions_over_100_lines + reason": {"functions_over_100_lines", "functions_over_60_lines"}}

# Look like breaches and are not: none of these is counted by any measure.
CLEAN = [
    (CORE + "a.rs", "fn f() {\n" + lines(58) + "}\n"),
    (CORE + "a.rs", "/// Waking every 2 ms while paused costs 4 % of a core (PLAN §11, the window's size rule).\nconst A: u8 = 1;\nconst B: &str = \"24 December 2026 Command::new\";\n"),
    (CORE + "a.rs", "// g().unwrap() unsafe println!(\"open\")\n/* /* static */ let _ = 1; */\n"),
    (CORE + "a.rs", "const A: &str = \"x.unwrap() unsafe { println!() } // not a comment\";\n"),
    (CORE + "a.rs", "fn f<'a>(x: &'a str) -> char { '\"' }\nconst B: &str = \"static \\\" bool\";\n"),
    (CORE + "a.rs", "#[cfg(test)]\nmod tests {\n    fn f(on: bool) { g().unwrap(); h(\"open\"); }\n}\n"),
    (CORE + "a/tests.rs", "fn f() { g().unwrap(); }\n"),
    (CORE + "media/sys.rs", "fn f() { unsafe { g() } }\n"),
    (CORE + "log.rs", "static SINK: Mutex<u8> = Mutex::new(0);\nfn f() { eprintln!(\"x\"); }\n"),
    (CORE + "command.rs", "const A: &str = \"open\";\n"),
    (BIN + "protocol/writer.rs", "fn f() { io::stdout().lock(); }\n"),
    (BIN + "a.rs", "// §14 allowed: the log's module name\nconst A: &str = \"audio\";\n"),
    (BIN + "a.rs", "const A: &str = \"cannot open the window\";\n"),
    (CORE + "a.rs", "fn f() -> bool { true }\nstruct S { on: bool }\nfn g(h: impl Fn(u8)) { let on: bool = true; }\n"),
    (CORE + "a.rs", "fn f() {\n    // Best effort: the file may be gone.\n    let _ = g();\n    let a = g().ok();\n}\n"),
    (CORE + "a.rs", "#[expect(dead_code, reason = \"built in M1\")]\nfn f() {}\n"),
    (CORE + "a.rs", "/// Doc.\n// §22 allowed: one table of commands reads best whole\n#[must_use]\npub fn long() {\n" + lines(70) + "}\n"),
    (CORE + "a.rs", "fn f() {\n    // The state file is optional: no file is the defaults.\n    let s = fs::read_to_string(p).unwrap_or_default();\n"
                    "    let t = File::open(p).unwrap_or_else(|e| panic!(\"{e}\"));\n    let n = fs::read(p)?.len();\n}\n"),
    (CORE + "a.rs", "fn f() {\n    // §4 allowed: the driver's own name,\n    // in two lines\n    if name.contains(\"x\") {}\n}\n"),
    (CORE + "a.rs", "fn f() {\n    // §4 allowed: the driver's own name\n    if title.contains(\"x\") {}\n    if titles.len() == 1 {}\n}\n"),
    (CORE + "a.rs", "const A: u8 = 1;\n" * 100 + TEST),
    ("tests/a.sh", "# §7 allowed: the pause of a poll\nsleep 0.1\n"),
]


def run(script, root):
    return subprocess.run([sys.executable, "-I", os.path.join(HERE, script), "--root", root],
                          capture_output=True, text=True, timeout=30)


def write(root, path, text):
    full = os.path.join(root, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8") as f:
        f.write(text)


def counted(case):
    """The measures above zero for one case, with their counts."""
    path, text = case
    with tempfile.TemporaryDirectory(prefix="magplay-compliance-") as root:
        write(root, CORE + "lib.rs", "//! Doc.\n")
        write(root, path, "fn no_doc() {}\n" if text is None else "//! Doc.\n" + text if path.endswith(".rs") else text)
        done = run("measure.py", root)
        if done.returncode:
            sys.exit(f"selftest: measure.py failed on {case!r}:\n{done.stderr}")
        return {name: int(n) for name, n in (line.split() for line in done.stdout.splitlines()) if n != "0"}, done.stdout


def owners(doc):
    with tempfile.TemporaryDirectory(prefix="magplay-compliance-") as root:
        write(root, "docs/architecture.md", "## Owners: where each thing lives\n" + doc)
        write(root, "tests/compliance-baseline.txt", "# c\nsome_measure 0\n")
        write(root, CORE + "lib.rs", "fn real_test() {}\n")
        return run("owners.py", root).returncode


def main():
    wrong = []
    for name, cases in BREACHES.items():
        for case in cases:
            want = {m: 1 for m in {name.split(" + ")[0]} | ALSO.get(name, set())}
            got, _ = counted(case)
            if got != want:
                wrong.append(f"{name}, planted in {case[0]}: expected {want}, counted {got}")
    for case in CLEAN:
        got, out = counted(case)
        if got:
            wrong.append(f"clean code in {case[0]} was counted: {got}\n{case[1][:300]}")
    measures = {line.split()[0] for line in out.splitlines()}
    wrong += [f"measure {m} has no planted breach here" for m in sorted(measures - set(BREACHES))]
    for doc, want in (("measure `some_measure`, test `real_test`", 0), ("nothing", 1),
                      ("measure `some_measure`, measure `ghost`", 1), ("measure `some_measure`, test `gone`", 1)):
        if owners(doc) != want:
            wrong.append(f"owners.py on {doc!r}: expected exit {want}")
    if wrong:
        sys.exit("\n  ".join(["selftest: the compliance measures are wrong:", *wrong]))


if __name__ == "__main__":
    main()
