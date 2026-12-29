# MagPlay Coding Rulebook

This is the standing rulebook for MagPlay code. It follows Magvault's rulebook (`docs/coding-rulebook.md` in `odofad/magvault`), adapted to a real-time player with a protocol, a window, sound and the GPU. Where a rule is Magvault's unchanged, it says so in few words. Where it differs, it says why.

Priority: **readable, predictable, and easy to modify**. Behaviour rules in `PLAN.md` and the protocol `magplay/1` take precedence over style preferences when they conflict.

## 1. Tooling & Enforcement

- MagPlay starts clean: formatting and Clippy apply from the first commit that has Rust code. There is no formatting-only commit to wait for (Magvault needed one).
- Before every commit: `tests/run.sh fast` (testing guidelines §9). It runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, the tests and the compliance measure.
- CI must fail on formatting, Clippy warnings, a failed test or a compliance count above zero.
- `tests/hooks/pre-push` runs the quick checks (formatting, Clippy, the tests, the compliance measure) before every push, as Magvault's. Install it once per clone: `git config core.hooksPath tests/hooks`. Skip it only knowingly: `git push --no-verify`.
- `rustfmt.toml`: `max_width = 120`, `use_small_heuristics = "Max"` (as Magvault).
- `clippy.toml`: `too-many-lines-threshold = 100`, `allow-unwrap-in-tests = true`, `allow-expect-in-tests = true` (as Magvault).
- Workspace lints in the root `Cargo.toml`, shared by every crate: Clippy `too_many_lines`, `unwrap_used`, `fn_params_excessive_bools`, `undocumented_unsafe_blocks`, `print_stdout`, `print_stderr`, `dbg_macro`, `float_cmp`, `cast_possible_truncation`, `cast_sign_loss` at `warn` (so `-D warnings` makes them errors); `missing_docs` at `warn` in the two library crates.
- Prefer `#[expect(..., reason = "...")]` over `#[allow(...)]` when suppressing a lint. The reason says why the rule does not fit here.
- Edition 2021 (as Magvault). `rust-version = "1.93"`: Ubuntu 26.04's own Rust, which Launchpad builds the PPA with (PLAN §11, 18 December 2026). Clippy's `incompatible_msrv` lint checks it, and CI builds with 1.93 exactly. A crate version that needs newer Rust cannot be used. Raising the version is the owner's decision.
- **The compliance measure** (`tests/compliance.sh`, as Magvault's) counts the breaches of this rulebook that can be counted: functions over 60 and over 100 lines, files over 800 lines, `unwrap` calls, `unsafe` outside `sys` modules, bool parameters, global statics, prints in library code, string literals for protocol words, errors matched by text, our own words compared to decide something, read errors turned into defaults, ignored results, fixed sleeps in tests, modules without docs or unit tests. MagPlay starts at zero, so the baseline is zero and stays there. An `#[expect]` quiets Clippy, not the measure: a breach is counted all the same, and so is an `#[allow]` or an `#[expect]` without a reason. Some counts can be answered in place, with a comment that gives the reason: `§14 allowed: <why>` for a string that only looks like a protocol word, `§7 allowed: <why>` for a sleep inside a poll, `§4 allowed: <why>` for a decision by another party's words, each on the same line or in the comment just above it; and `§22 allowed: <why>` just above a function of 61 to 100 lines (§22). A read error turned into a default is answered by any comment on it or just above it. `tests/compliance/selftest.py` plants a breach of each kind and checks that it is counted; a new measure needs its case there.

## 2. Project Structure

One Cargo workspace of three crates (PLAN §3). Magvault's rule is "no workspace until there is a clear reason"; here the reason is reuse outside the binary: Rust hosts use the two libraries directly.

```
Cargo.toml              # workspace: members, shared lints, shared dependency versions
crates/
  magplay-core/         # library: open, decode, the frame cache, clocks, sound, commands. No window.
    src/
      lib.rs            # module declarations and the public API only
      error.rs          # Error and ErrorCode
      log.rs            # the one log sink (stderr and the daily file)
      clock.rs          # Clock: monotonic, and manual for tests
      command/          # Command, Event and Key types (the protocol's vocabulary)
      media/            # probe, decode (video), audio (decode to f32); sys.rs holds every unsafe call
      time/             # rationals, frame <-> time; timecode/ (drop-frame included)
      player/           # the state machine that applies commands; feed, cache, readout
      sound/            # engine (the sound thread), device (cpal), ring, mixer, meters
      blockcode.rs, fixture.rs   # test support: the fixtures' frame numbers and manifest
  magplay-view/         # library: the window and drawing (winit, wgpu). No decoding.
    src/
      window.rs         # the Wayland window, its surface, the event loop
      adapter.rs        # which GPU backend, in MagPlay's order
      picture.rs, colour.rs, meters.rs, overlay/   # what is drawn, each with its shader
      keys.rs, keynames.rs   # the key map, and winit's names as the protocol's
      state.rs          # the state file (the window's size)
      shaders/          # WGSL files, loaded with include_str!
  magplay/              # binary: the protocol on stdin/stdout, joining core and view
    src/
      main.rs           # thin: parse arguments, set up the log, call run()
      protocol/         # JSON Lines reader and writer, the only stdout writer
      run/              # the loop: commands to the player, frames to the screen, sound
debian/                 # the package; make-source.sh vendors the crates, as the package site's tool does
share/                  # magplay.1 and third-party.txt
fixtures/
  make.sh               # makes the test clips (testing guidelines §5)
  make.py               # the list of clips and how each is drawn
  out/                  # generated, ignored by git
tests/
  run.sh                # fast | full | push (what the hook runs)
  hooks/pre-push
  compliance.sh         # the rulebook's counts; compliance/ has the measures and their self-test
  fixtures.sh           # makes the clips when needed and checks them; fixtures/ has the check
  contract/             # protocol transcripts and their reference copies; check.py runs them
  view/                 # the window in a headless sway (sway.sh), and its readers
  third-party.sh, man.sh, protocol-doc.sh, debian.sh   # the list, the page, the doc, the package
```

- The layout above is as built at M5.4 (24 December 2026). A module moves or splits when it grows (§22), one move per commit, and this list follows in the same commit.
- `main.rs` stays short: arguments, log, dispatch.
- `magplay-core` never depends on `magplay-view`, `winit` or `wgpu`. It runs headless; tests use that.
- `magplay-view` never decodes or keeps playback state. It draws the frame it is given and reports input.
- The binary holds no player logic. It translates lines to `Command`s and `Event`s to lines.
- Prefer vertical slices (by domain) inside each crate, as Magvault.
- When you would write the second copy of a helper, extract it instead.
- Every thing with one owner is a row of the **Owners table** in `docs/architecture.md` (as Magvault's): the thing, the one module that owns it, what everyone else uses, and the check that fails when someone goes around the owner.
  - Read the table before adding code that touches one of its things. Go through the owner; never write a second way around it.
  - A change that adds such a thing adds its row in the same commit, with a compliance measure or a test when one can be written, else "review only".
  - A change that moves an owner updates its row in the same commit.
  - A new compliance measure gets its row (or a place under "Checks with no single owner") in the same commit. The compliance script fails when the table and its baseline do not name the same measures.

## 3. Naming & Style

As Magvault §3: the Rust Style Guide and API Guidelines; `UpperCamelCase` types, `snake_case` functions, `SCREAMING_SNAKE_CASE` constants; `as_` / `to_` / `into_`; no `get_` prefix; methods over free functions when there is a clear receiver.

- Newtypes for the distinctions that cause bugs in a player: `FrameNumber`, `Pts` (in a stream's time base), `TimeBase`, `FrameRate`, `FlatChannel`, `Timecode`. Never pass a bare `i64` or `f64` where one of these is meant.
- No bool parameters. Use an enum or a named struct (`Paused::Yes`, `Direction::Back`). JSON fields of the protocol may be bools; the Rust function that applies them takes the enum.
- Protocol names (`snake_case` in JSON) map to Rust enum variants through `serde` renames, never by hand-written strings (§14).

## 4. Error Handling

Use the standard library and `serde`'s errors. Do not add `thiserror` or `anyhow` (as Magvault).

- `magplay-core` has one `Error` type with an `ErrorCode` enum and a context message. `ErrorCode` holds the protocol's stable codes (`not_found`, `unreadable`, `no_video`, `decode_failed`, `bad_command`, `bad_value`, `no_device`, `no_gpu`, `no_display`) and nothing else. An internal failure that has no code of its own maps to the nearest one, chosen in one place.
- Callers match on the code, never on the message text.
- Never decide by our own words either: a log line, an error's message or a title is for people. What the code, or a test, needs to know travels as a type (an enum, a code, a field of an event). Names a driver or a file gives us are another party's words: deciding by them is allowed where nothing typed exists, with a comment saying so. (Magvault's rule and its measure `text_decisions`, from its audit of 19 December 2026.)
- A read that fails is never an answer. Only a missing file (`NotFound`) may mean "empty", "off" or "not there". Any other error is passed on or said, never turned into a default with `unwrap_or_default()`, `unwrap_or(…)`, `.ok()` or an `Err(_)` arm. This holds for standard input, the state file, the log folder, a clip, the fixtures' manifest. A deliberate default keeps a comment saying why. (Magvault's rule and its measure `read_errors_as_defaults`.)
- Prefer `?`. Add context at boundaries: opening a file, FFmpeg calls, the audio device, the GPU, the state file.
- No `unwrap()` outside tests. `expect()` only for a true invariant, and the message states the invariant.
- Never panic on a bad file, a bad command, a missing device or a decode error. These are values: an `error` event, a skipped frame, silent playback.
- A panic is a bug. A thread must never die silently: the host must get an event or see the process exit (design philosophy §9).
- `# Errors` on every public function of the two library crates that returns `Result`. They are real libraries for Rust hosts, so this is stricter than Magvault's binary crate.
- Never ignore a `Result`. `let _ =` only for best-effort cleanup, with a comment.

## 5. Ownership & Borrowing

As Magvault §5: borrow (`&str`, `&Path`, `&[T]`) when not storing; own when storing or sending; no `.clone()` to quiet the borrow checker; iterators over index loops when clearer.

- Decoded frames are large. Move them, or share them behind `Arc` when the cache and the window both need one. Never copy a frame's planes to pass it on.
- Reuse buffers on the hot paths (decode, upload, mixing) instead of allocating per frame.

## 6. Documentation

As Magvault §6:

- `//!` module docs for any non-trivial module: what it does, its invariants, and when not to use it.
- Public items: a first sentence of about 15 words or fewer.
- `# Errors`, `# Panics` and `# Safety` where they apply.
- Comments explain **why**, not what, and not history. No test dates in comments: not which test, finding, report or session found the reason, and no date; the reason itself stays ("waking every 2 ms while paused costs 4 % of a core"), and PLAN §11 and `docs/tests/` hold what happened when. The compliance measure `dated_comments` counts breaches.
- Especially worth a comment here: which clock is master and why, rounding in time conversions, ordering between threads, what may not happen in the audio callback, and why a frame is dropped.

## 7. Testing

The testing guidelines (`docs/testing-guidelines.md`) expand this section.

- Unit tests next to the code (`#[cfg(test)]`). Integration tests in each crate's `tests/`.
- Test contracts and observable behaviour, not implementation details.
- One focused test that would have caught a real bug beats broad happy-path coverage.
- A regression test for every bug found by hand or on hardware.
- Fixtures are made by script. Never commit media files.
- Poll instead of fixed sleeps. Test doubles are labelled (`NullAudioSink`, `ManualClock`).
- `tests/run.sh fast` before each commit; `tests/run.sh full` before each push.
- A test on real hardware after touching decoding, the clocks, sound, drawing, the window or keys (testing guidelines §10).

## 8. Change & Extensibility

As Magvault §8:

- Prefer a new function or module over growing a large one when the change is orthogonal.
- Keep each module's public surface small.
- When behaviour in `PLAN.md` or the docs changes, update them in the same change.
- Avoid deep trait hierarchies and heavy generics until there is a clear need. One trait is expected where a test double replaces a device or a clock (the audio sink, the clock); that is a clear need.
- Keep formatting, refactoring and feature changes in separate commits.
- Closed milestones are stable contracts for what can be observed: the protocol, error codes, exit codes, log lines and the state file.

## 9. Logging & Output

- **Standard output carries the protocol and nothing else.** One writer owns it (`magplay/src/protocol`). A stray `println!` corrupts the host's stream, so the library crates never print (Clippy `print_stdout` and `print_stderr`).
- **The log** goes through one log module to two places: standard error, and MagPlay's own daily file `$XDG_STATE_HOME/magplay/logs/YYYY-MM-DD.log` (UTC days). Both use Magvault's line format with the milliseconds added: `2026-12-18T13:58:03.120Z  INFO   audio     message` (UTC time to the millisecond, so a hardware test can time the lines; level; module; message). One entry per line; control characters in a message are escaped.
- Files older than 30 days are deleted at startup (Magvault's default). Debug lines are off unless the `--debug` switch is given.
- A log file that cannot be written is not an error: MagPlay logs to standard error only and says so once.
- Log lines are a contract (as Magvault): changing their wording updates the docs and tests in the same change. The debug lines tests read, whole: `surface <format>, <present mode>, <W>x<H>` once the window can draw; `frame <N> on screen` on the draw that presents a frame uploaded since the last (every change of frame, at most ten a second; always the first frame after an `open` or a `seek`, whatever its number, and after the picture was cleared; never for a redraw of the same picture); `key <key> with <modifiers>: <command>` and `full screen On|Off` for a hardware test's transcript.
- Log what is needed to diagnose later: the file opened, its streams and rates, the backend chosen, frames skipped and why, device changes, errors with their code.
- Never log per frame at the default level. Per-frame detail is at `trace`, off by default, and never inside the audio callback (§18).
- Paths may hold names people chose. Log them escaped, never as a raw string.

## 10. Unsafe & FFI

- Minimise `unsafe`. Use `ffmpeg-next`'s safe API first.
- Every `unsafe` block lives in a module named `sys` (as Magvault's `sys` / `db`), has a `// SAFETY:` comment stating the invariant, and is wrapped by a safe function. Clippy `undocumented_unsafe_blocks` checks the comments; the compliance measure counts `unsafe` outside `sys`.
- No panic may cross an FFI boundary (FFmpeg callbacks, the audio callback).
- MagPlay starts no external programs at runtime (the compliance measure `programs_started` counts any). The fixture script and tests that run `ffmpeg` or `ffprobe` keep Magvault's rules: no shell interpolation of names, `LC_ALL=C` when output is parsed, a timeout on every run.

## 11. Dependencies

Magvault keeps one dependency on purpose. A player cannot: decoding, a GPU window and a sound device each need a crate. The list is short on purpose and every crate earns its place.

| Crate | Why | Used by |
|---|---|---|
| `ffmpeg-next` | Decoding, seeking, `swresample` (PLAN §3); links the system's FFmpeg | `magplay-core` |
| `cpal` | The sound device (ALSA, reaching PipeWire) | `magplay-core` |
| `winit` | The window and keys, on Wayland only | `magplay-view` |
| `wgpu` | Drawing: Vulkan first, GL as the fallback | `magplay-view` |
| `ab_glyph` | Draws the overlay's text from DejaVu Sans Mono (`fonts-dejavu-core`); small, and covers accented Latin letters | `magplay-view` |
| `serde` (derive) | The protocol's types (`Command`, `Event`) | `magplay-core`; `magplay`, to read a line's `id` |
| `serde_json` | Reading and writing the protocol's JSON Lines | `magplay`; `magplay-core`'s tests only (a dev-dependency) |

- Any other crate (a lock-free ring for the audio thread, for example) is added only with a reason in its commit message (PLAN §3), and this table is updated in the same commit.
- No crate for errors, logging frameworks, argument parsing or async runtimes. The standard library does these.
- Pin versions in `Cargo.lock`. Shared versions live in the workspace `Cargo.toml`.
- `share/third-party.txt` (`format: magplay-third-party/1`) lists every crate in the build with its version and licence, written from `Cargo.lock` by `tests/third-party.sh --update` and checked by `tests/third-party.sh` in the fast suite (as Magvault's). The Debian copyright file (M5.1) is made from it.
- Turn off default features and enable only what is used (`wgpu`: Vulkan and GL; `winit`: Wayland only, never its X11 feature). Review features when a version changes.
- Everything must build offline from `cargo vendor` output (PLAN §6), so no build script downloads anything.
- FFmpeg is Ubuntu 26.04's, 8.0. The `ffmpeg-next` version chosen must build against it (PLAN §3).

## 12. Never Touch the Media

MagPlay's version of Magvault's data-integrity rules (§12 there).

- Media files are opened read-only. No code path writes, renames, locks or deletes a file it plays.
- MagPlay writes only its state file and its log files, under `$XDG_STATE_HOME/magplay/` (PLAN §2.11).
- The state file is written to a temporary file in the same folder, then renamed.
- A state file that is missing or broken is not an error: MagPlay uses defaults and logs a warning.

## 13. One Command Path

Magvault's "the TUI and the CLI run the same code", for a player:

- A key pressed in the window becomes the same `Command` that the protocol sends. There is one code path that applies a command.
- The player's state changes only by applying a `Command`. Nothing else mutates it.
- Every key has its command (`docs/key-command-parity.md`). A new key needs its command first.

## 14. Typed Vocabulary

- No string literals for commands, events, fields, states, error codes, key names or rates. They are enums and named constants; `serde` renames give the protocol's spellings.
- A protocol word is spelled once in the code, on its type.
- The compliance measure counts string literals that match protocol words outside the protocol types.

## 15. The Protocol

`magplay/1` is a contract with other programs (PLAN §4, design philosophy §5).

- **Add only.** New commands, events, fields and error codes may be added. Nothing is removed, renamed, or changes meaning or type. Anything else is `magplay/2` and the owner's decision.
- Unknown fields are ignored (never `deny_unknown_fields`). Unknown commands get an `error` event with `bad_command`.
- Every command with an `id` gets exactly one `ok` or `error` with that `id`.
- One line in, at most one command. One event out, exactly one line. The writer flushes after every line.
- Input is untrusted (§20): a line that is too long, not UTF-8 or not JSON is a `bad_command` error, and MagPlay keeps reading.
- `position` events while playing are limited to 10 a second (PLAN §4); the limit lives in one place.
- Any change to the protocol updates `PLAN.md` §4 and `docs/protocol.md`, the contract transcripts and the tests in the same commit.

## 16. Time and Frames

Most player bugs are off-by-one-frame bugs. These rules prevent them.

- Frame identity is **integer**. A frame is found by its presentation time (`Pts`) in the stream's time base. Frame N's time is worked out from the first frame's time and the frame rate with integer rationals. Never by counting packets, never through `f64`.
- Rates and time bases are rationals (`30000/1001`), kept as integers. A rounding step names its direction (down, nearest) in the code and in a comment.
- `f64` seconds appear only where a person or the protocol reads them (`seconds`, `duration_s`), converted at the edge.
- Timecode, drop-frame included, lives in one module and is tested at every boundary: minute changes, the tenth minute, midnight, 23.976, 29.97 drop and non-drop, 59.94.
- A frame number never goes below 0 or past the last frame. Seeks and steps clamp, and the clamp is visible in the `position` event.
- Clocks are injected (`Clock` trait) so tests run on a `ManualClock`. The real clocks are the audio clock and a monotonic clock (PLAN §3). Never `SystemTime` for playback.

## 17. Threads and Channels

PLAN §3 names the threads: decode, audio, window, protocol.

- Each thread owns its state. Threads talk through channels of typed messages. No shared mutable state beyond them, and no `Mutex` around player state.
- Every queue is bounded. A full queue makes the producer wait or drop by a stated rule. Never an unbounded queue.
- Every thread can be told to stop and stops promptly. Shutdown order is written down in the module that starts the threads.
- A thread that fails sends an error message before it ends (§4).
- The window thread runs `winit`'s event loop and never blocks on decoding.

## 18. The Audio Callback

The `cpal` callback runs on a real-time thread. A glitch there is heard.

- Inside the callback: no allocation, no locks, no logging, no I/O, no blocking calls, no panics.
- It reads from a preallocated ring that the decode side fills, and mixes into the output buffer. That is all.
- Meters are computed in the callback with fixed work per sample and passed out without locking.
- When the ring runs dry it outputs silence and counts the underrun; the count is logged outside the callback.
- The audio clock's time is published from the callback as an atomic value.

## 19. Drawing (GPU)

- Shaders are WGSL files in `magplay-view/src/shaders/`, loaded with `include_str!`. No shader source in Rust strings.
- YUV to RGB happens in the shader, from the stream's colour tags (BT.601 / BT.709, limited or full range). A stream with no tags is BT.709, limited range (PLAN §3). Log footage is shown as it is: no grading, no tone mapping. The CPU never converts colours.
- Textures and buffers are made once per clip size and reused. A frame upload writes into existing textures.
- Adapter order: a real GPU on Vulkan, then a real GPU on GL, then software rendering. MagPlay picks it itself; `wgpu`'s own choice takes software Vulkan over a real GPU on GL (PLAN §11). The backend in use is reported in `hello` (`backend`). No usable backend is `no_gpu`.
- The present mode is set to `Fifo`, never left to `wgpu`'s default: on RADV that is `Mailbox`, which draws far more often than the screen refreshes (PLAN §11).
- The surface format is chosen by MagPlay, not left to `wgpu`'s first offer: 8 bits a channel and not sRGB (`Bgra8Unorm` or `Rgba8Unorm`) when offered. Video is already gamma-encoded, so an sRGB surface would encode it twice; a float surface (Intel's Vulkan offers `Rgba16Float` first on a real screen) leaves the encoding to the compositor and takes twice the memory per frame (the stick's test of 23 December 2026, finding 2).
- The window is a native Wayland window with the app id `magplay`, set in one place; the app id is a contract (compositor rules match on it). No Wayland session is `no_display`. MagPlay never asks for a position or to stay on top.
- The picture keeps its aspect ratio (letterboxed) at every window size.
- Overlay text is drawn so it stays readable at the smallest window size (testing guidelines §11).

## 20. Trust Boundaries

- Every protocol line is untrusted: length-limited, parsed, validated, then applied. Values are checked against their range (`rate`, `volume`, `frame`, `size`) and refused with `bad_value`.
- Media files are untrusted. FFmpeg's errors become `ErrorCode`s. A malformed file must never crash, hang or exhaust memory: limits on frame sizes and cache bytes apply.
- Paths come from the host. MagPlay opens them read-only and does nothing else with them.
- Never log secrets. (MagPlay has none today; a host may put private names in titles and paths, so they are escaped, §9.)

## 21. File Formats

As Magvault §17 (`docs/formats.md` lists them):

- A version line at the top (`format: magplay-state/1`).
- A round-trip test.
- Control characters escaped on screen and in the log.
- The protocol is versioned in `hello` (`protocol: magplay/1`).

## 22. Size Limits

As Magvault §18:

- Functions stay under 60 lines. One of 61 to 100 lines needs a reason in place, `// §22 allowed: <why>`, in the comments just above it: the reason says what splitting would lose. A long `match` over commands, keys or fields is made a table instead (owner, PLAN §11, Q21).
- Over 100 lines always fails: split it.
- Split files over about 800 lines.
- Test functions are exempt from the function limits; test files still split at about 800 lines.

## 23. Global State

- None, except the log sink.
- No `static mut`, no lazily set globals for configuration, devices or paths. They are passed in.
- Never cache a failure: a device or backend that failed is tried again when asked again (Magvault's defect D1).

## 24. Portability

MagPlay is built for Ubuntu 26.04 only: no Mac build, and Windows is not planned (PLAN §11, 18 December 2026). Portability is kept only where it costs nothing:

- Platform-specific code lives in one module per crate, behind `cfg`, with the other platforms' arms marked as not supported.
- Paths are `Path`/`PathBuf`, never strings joined with `/`. The state folder comes from one function.
- No Linux-only API outside those modules.

## 25. Checklist Before Merging

- [ ] `tests/run.sh fast` passed for every commit; `tests/run.sh full` before the push
- [ ] Compliance counts all zero
- [ ] No new string literals for protocol words, states or codes
- [ ] Protocol changes are additions only, with `PLAN.md` §4, transcripts and tests updated
- [ ] Log, error-code or format wording changes are reflected in the docs and tests
- [ ] New public library items have short docs and `# Errors` where relevant
- [ ] No new `unwrap`; `expect` only for stated invariants
- [ ] No read whose error becomes a default; nothing decided by a message's or a log line's wording
- [ ] Nothing new in the audio callback that allocates, locks, logs or blocks
- [ ] Every new key has its command (`docs/key-command-parity.md`)
- [ ] New crates are justified in the commit message and in §11
- [ ] `PLAN.md` or the docs updated if observable behaviour changed
- [ ] Hardware test done if decoding, clocks, sound, drawing, the window or keys were touched

---

Sources: Magvault's coding rulebook (`odofad/magvault`, `docs/coding-rulebook.md`), the official Rust API Guidelines and Style Guide, and the Microsoft Pragmatic Rust Guidelines (2026.6), as Magvault's.
