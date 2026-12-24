# MagPlay: security and maintainability audit, 24 December 2026

By the cloud session, at the owner's ask, with M0 to M5 built and tested on the stick (`c12b785`). Magvault was read at `ccd5a2d` for its compliance measures and its audits' form. What the audit found that could be fixed was fixed the same day, one commit each (section 3); what is left is for the owner (section 6).

**How it was done.** The code was measured (section 2); hostile host lines and hostile media were sent to a release build headless and in a headless sway, with the memory watched (section 3 and 7); every crate in `Cargo.lock` was checked against the RustSec advisory database of the day; the threat model below was walked through owner by owner; Magvault's compliance measures were compared with MagPlay's one by one (section 4).

**The threat model.** MagPlay is a local player driven by one host over its standard input, playing files the host names. Three things reach it from outside: the host's lines (Magvault's, but any line is treated as untrusted: length-limited, parsed, validated, then applied, rulebook §15); the media files (a camera's card, a proxy from a cache that may be half-written or broken, anything FFmpeg will open); and the environment and files of the account it runs under (`WGPU_BACKEND`, `MAGPLAY_DECODE_THREADS`, the state file, the log folder). It starts no programs, opens no network, and writes only its log and its state file. The harm it can do is to itself and its host: hang, crash, take the machine's memory, or play the wrong frame.

## 1. Verdict

**Sound, with four faults found and fixed.** No way was found for a host line or a media file to make MagPlay run code, read a file it was not given, or write outside its two files. The protocol's validation held against every hostile line tried (section 7). Two faults let a stray input take the process down: an unbounded thread count from the environment (the kernel ended MagPlay for lack of memory), and a title wider than the GPU's largest texture (a panic in the window's thread). Two more were in how it dies: a panic on the player thread left the window open with nothing answering the host, and a panic anywhere was exit 101 with its message on standard error alone, against the contract's 0, 1 and 2. All four are fixed and tested.

Maintainability is good: no function over 60 lines, no file over 800, no `unwrap`, no `unsafe` outside `media/sys.rs`, every module documented and tested, 222 unit tests and 20 contract transcripts, the Owners table checked against the baseline by script. Two of Magvault's measures were missing and one of them found 26 breaches of rulebook §6 (comments carrying test dates); both measures are in now, at zero.

## 2. Measurements

| | Value |
|---|---|
| Production lines (tests cut out) | 7,908 in three crates: core 8,235 with tests, view 2,718, bin 1,254 |
| Largest files | `window.rs` 657, `player/mod.rs` 581, `time/mod.rs` 467 (limit 800) |
| Functions over 60 lines | 0 (Magvault: 26) |
| `unwrap` / `expect` / `panic!` in production | 0 / 0 / 0 (`fixture.rs` and `blockcode.rs`, test helpers in the library, panic by design: section 5) |
| `unsafe` blocks | 3, all in `media/sys.rs`, each with its argument |
| `as` casts | 32, every lossy one under `#[expect]` with a reason (9) |
| `bool` parameters | 0 (Magvault: 32) |
| Comments carrying history | 26 before this audit, 0 after |
| Unit tests / contract transcripts / view tests | 222 / 20 / `tests/view/sway.sh` with 24 checks |
| Compliance measures, all zero | 20 (18 before) |
| Crates in the runtime tree / in `Cargo.lock` | 157 / 271; direct: `ffmpeg-next`, `cpal`, `wgpu`, `winit`, `ab_glyph`, `serde`, `serde_json` |
| RustSec advisories against `Cargo.lock` | 0 vulnerabilities; 2 unmaintained (section 5) |
| Threads | 4 named (`host-lines`, `player`, `decode`, `sound`), one mutex per shared thing, every lock poison-tolerant |
| Programs started, network opened | none, none (measure `programs_started`) |

## 3. Findings fixed

| | Severity | What | Fix |
|---|---|---|---|
| S1 | medium | `MAGPLAY_DECODE_THREADS=100000` made FFmpeg allocate a decoder state per thread; the kernel ended MagPlay for lack of memory. Whoever starts MagPlay sets its environment, so a typo there took the player down. | Bounded to 0–16 (FFmpeg's own cap); outside that, a warning and the default. `b285e55` |
| S2 | medium | A title of 60,000 characters made a text block wider than the GPU's largest texture; wgpu's validation panicked the window's thread (exit 101, checked in a headless sway). A host passes clip names through as titles. | The typesetter takes the width it may use and cuts each line where it stops fitting, drawing only those glyphs (test `a_line_longer_than_the_window_is_cut…`). `b664f1c` |
| R1 | medium | A panic on the player thread left the window open with nothing answering the host: the host's lines went unanswered for ever (Magvault reads until standard output closes). | A guard closes the window as the thread ends, however it ends, and the exit code is 1. `9be9df6` |
| R2 | low | A panic anywhere was exit 101 with its message on standard error alone; the contract says 0, 1 or 2, and a host's log keeps MagPlay's log, not its standard error. | A panic hook writes the thread, the place and the message to the log; the window's loop and the headless loop end with exit 1 (`log::panics_to_the_log`, test `a_panic_is_one_line…`). `9be9df6`, `b664f1c` |
| M1 | low | 26 comments carried history (a test, a finding, a date) against rulebook §6, and no measure counted them. | Each reworded to keep its reason and lose its history; measure `dated_comments`. `39cca96` |

## 4. Magvault's compliance measures, compared

Magvault has 31 measures, MagPlay had 18. Each of Magvault's, and what MagPlay does with it:

| Magvault's measure | MagPlay |
|---|---|
| `functions_over_100_lines`, `functions_over_60_lines`, `files_over_800_lines`, `unwrap_calls`, `ignored_results`, `read_errors_as_defaults`, `global_statics`, `modules_without_doc`, `modules_without_unit_tests`, `text_decisions`, `bool_parameters` | the same, all at zero |
| `errors_matched_by_text` | `error_text_matches`, tests included (wider) |
| `prints_in_core` | `prints_in_libraries` and `stdout_writers` (the protocol writer alone may print) |
| `e2e_fixed_sleeps` | `fixed_sleeps_in_tests`, scripts and Rust tests |
| `unsafe_outside_sys_db`, `extern_c_outside_sys_db` | `unsafe_outside_sys`; there is no `extern "C"` anywhere (FFmpeg comes through `ffmpeg-next`), so no measure for it |
| `commands_outside_cmd` | **added as `programs_started`**: a player starts none, so the count is zero everywhere, tests included |
| `dated_comments` | **added**, with the words MagPlay's history uses (the stick, a finding, a milestone's test, a date, `perf`) |
| `state_literals`, `kind_literals`, `action_literals`, `meta_key_literals`, `serve_words_outside_gate` | `protocol_literals`, one measure for every protocol word (rulebook §14) |
| `positional_row_reads`, `sql_in_tui_or_cli`, `hand_written_transactions`, `ignored_db_writes`, `cli_uses_tui`, `shared_keys_in_screens`, `requests_outside_tracker`, `requests_built_by_hand`, `rework_markers` | no database, no TUI, no requests, no rework: not applicable |
| — | MagPlay's own, which Magvault lacks: `unexplained_suppressions` (an `#[allow]` or `#[expect]` needs a reason), `stdout_writers` |

Both repositories' measures are kept to zero by the same mechanism (`tests/compliance.sh`, the Owners table naming every measure, a self-test that plants a breach for each). MagPlay's baseline is all zeros by rule where Magvault's is a ratchet; nothing to change.

## 5. Open points, not defects

- **Unknown fields in a command are passed over** (`{"cmd":"audio","mix":"zz"}` is `ok`). That is the forgiving reading of a contract that only grows: an older MagPlay given a field it does not know plays on. The cost is that a host author's typo is never told. The alternative (`deny_unknown_fields`) would make every addition to `magplay/1` a `bad_value` on an older player. **The owner chose to keep it**, and `docs/protocol.md` section 7 is the rule in full.
- **Two unmaintained crates** in the tree: `ttf-parser` 0.25 (through `ab_glyph`, the only font crate in use; RUSTSEC-2026-0192, informational) and `xml-rs` (a build-time dependency of `winit`'s Wayland bindings, not in the binary). Neither has a vulnerability. Watch `ab_glyph` for a move to a maintained parser; nothing to do now.
- **Test helpers ship in the library**: `magplay-core::fixture` and `::blockcode` are `pub` because other crates' tests use them, so their `panic!`s are in the release library (not reached by the binary; the linker drops them). **Done the same day:** both are behind `magplay-core`'s `test-support` feature, which the other crates' dev-dependencies turn on; the binary has neither (`nm` finds no `fixture::` symbol).
- **A YUV 4:4:4 clip is `decode_failed`** ("cannot show pictures in YUV444P"): the drawing takes 4:2:0 and 4:2:0 10-bit only, which every proxy is (`docs/proxy-spec.md` V1). A camera's original file is not MagPlay's to play (Magvault hands it proxies). Noted so no one is surprised.
- **Frame threading multiplies the decoder's memory** by the thread count: an 8192×8192 clip took 800 MB on seven threads before failing on its pixel format. Proxies are 320p (HQ 1080p: 7 × 6 MB); nothing to do.
- **The state file is read whole** (`read_to_string`): a file of gigabytes under the account's own `~/.local/state` would be read. The account's own file; not worth a limit.

## 6. For the owner to decide

1. Unknown fields: keep passing them over (recommended), or refuse them. **Decided the same day: kept, and written out in full in `docs/protocol.md` section 7** (the rule, what it does not do, why, what a host author does instead, the mirror rule for hosts, what would be `magplay/2`), with the transcript `unknown_fields`.
2. Whether `tests/proxy-check.py` and the fuzzing script of section 7 (`tests/hostile-lines.py`, kept) go into the full suite as they are, or stay tools. The hostile-lines script runs in four seconds and is in the full suite from this audit; say if that is not wanted.

## 7. Checked and fine

- **Host lines.** Every case of `tests/hostile-lines.py`: frame numbers at `u64::MAX` and `-1`, seconds at `1e308` and `-1`, timecodes `99:99:99:99`, `::::`, letters; rates `1e9`, `0.5`, `16`, `-4`; steps of `±1e18` (clamped to the clip); window sizes `0x0`, `1x1`, `100000x100000`, `4294967295x4294967295` (the two big ones in a real window too: the compositor gives what it gives, no error, no panic); paths `""`, `/`, `/dev/null`, `/dev/zero`, `/dev/urandom`, `/proc/self/mem`, a NUL in the path, and FFmpeg's protocols `http:`, `concat:`, `subfile:`, `pipe:`, `file:` (all `not_found`: MagPlay checks the file exists before FFmpeg sees the name, so no protocol is ever opened); channels `999` and `-1`, volume `1e300` and `-1`; a 60,000-character title (S2); 5,000 keys in `own`; JSON nested 2,000 deep (`bad_command`, serde's limit); `null`, `[]`, a number for `cmd`; numbers beyond `f64`; commands with no clip open. Every one answered `bad_value`, `bad_command` or the right event, and MagPlay went on.
- **Media.** A `y4m` header claiming 30,000×30,000 (refused on open), 100,000 fps (opens; `duration_s` 0.0005; plays nothing wrong), 8 channels at 192 kHz (opens, 16-channel cap holds), one frame, 8192×8192, 10-bit HEVC at 1080p (211 MB with the 72 MB frame cache). The frame cache is bounded by bytes, and reverse play of a long GOP fills it and drops the far frames rather than growing: memory is bounded whatever the GOP.
- **Threads.** A decode thread that ends without its last word is `decode_failed` to the host, not silence. Every mutex lock tolerates poison. The sound callback allocates nothing and waits on nothing (the ring is atomics).
- **Files.** The log folder and the state file are under `$XDG_STATE_HOME` (or `~/.local/state`), the account's own; the state file is written to a temporary name and renamed; pruning deletes only `YYYY-MM-DD.log` names in the log folder; a broken state file is a warning and the defaults.
- **Package.** `hardening=+all`, no maintainer scripts, the binary at 0755 and nothing else executable; vendored crates stripped of prebuilt binaries; lintian quiet.
- **Lints.** Clippy pedantic with `-D warnings` on every target; `unwrap_used`, `print_stdout`, `print_stderr`, `undocumented_unsafe_blocks`, the two cast lints and `too_many_lines` denied.
