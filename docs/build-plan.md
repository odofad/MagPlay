# MagPlay build plan

How MagPlay gets built, step by step. `PLAN.md` says **what** MagPlay is (requirements, design, protocol, milestones). This says **in what order** and **how each step is proved**. Written 18 December 2026. When a step is done, mark its number with ✓ (`M1.3 ✓`) in the commit that finishes it.

## How to read it

- Milestones are PLAN §7's: M0 to M5. Before M0 there is one spike, S0.
- Each milestone is split into steps. **One step is one commit** (or a few, if the commit rulebook asks for a split), and every step leaves a build that passes `tests/run.sh fast`. A milestone ends with `tests/run.sh full` and a hardware test on the current stage's machine (testing guidelines §10).
- Each step says what it adds, how it is tested, and its size: **S** (an hour or two), **M** (about a day), **L** (several days).
- **Blocked by** names a question for the Magvault team (`docs/magvault-questions.md`, Q1…) or an open point (PLAN §10) that must be answered before that step starts. Steps not blocked can go ahead.
- After each milestone, **Magvault can** says what the Logging screen can use from it.

## Where it stands (24 December 2026)

| Milestone | Built | Hardware |
|---|---|---|
| S0, M0 | ✓ | ✓ (the roaming stick, 19 December) |
| M1 video | ✓ | ✓ (23 December, `docs/tests/2026-12-m1-stick.md`) |
| M2 sound | ✓ | ✓ (23 December, `docs/tests/2026-12-m2-stick.md`) |
| M3 seek, step, shuttle, timecode, overlay, loop | ✓ | tested 24 December (`docs/tests/2026-12-m3-stick.md`): works, three findings fixed the same day, two targets missed and worked on; met in M4's second round (seek 70 ms worst, 68 ms on the real proxy's GOP edges; 11.3 % CPU at 25 fps) |
| M4 reverse, keys, window, state file, errors, headless | ✓ | tested 24 December (`docs/tests/2026-12-m4-stick.md`): reverse, keys and the package pass; the state file's finding fixed the same day; the second round passed the same day (the state file, the seeks with frame threading, the CPU); M4.7 is Magvault's |
| M5 package, manual page, protocol doc, proxy sheet | ✓ M5.1, M5.3, M5.4, M5.6 | M5.5's install, use and removal passed on the stick (24 December); a clean VM still wanted; M5.2 upload is the owner's |

## Order and why

1. **Riskiest first.** The crates must build together with Ubuntu 26.04's Rust 1.93 and FFmpeg 8.0, and the window must open and draw on a real GPU under sway (the roaming stick), before anything is built on them. That is S0.
2. **Tooling before code** (M0), so every line is written under the rules from the start. MagPlay has no formatting-only commit and no compliance debt to clear later.
3. **Picture, then sound, then movement** (M1, M2, M3), as PLAN §7. Each one is a usable player.
4. **The host's needs last** (M4). Magvault's Phase 8 needs M1–M4 with headless mode when it starts, and has no date yet (its answers to Q9 and Q14), so the order stands.

---

## S0. Spike: prove the parts on Ubuntu 26.04 and the roaming stick

Hardware steps follow the test stages (PLAN §11, Magvault D43). At pre-alpha the hardware is **the roaming stick** (since 19 December 2026): a USB stick with Ubuntu Server 26.04 that is docked into different machines for development and tests. Docked first into an old ThinkPad. With no desktop, MagPlay runs on it under **sway**, the compositor of Magvault's logging stations, so the sway path is tested first and GNOME later. Every result names the **host** the stick was docked into: its CPU, GPU and driver. One install, many GPUs: the same stick can be docked into an Intel, an AMD and an NVIDIA machine. The ThinkPad (alpha) and the HP EliteDesk 705 G4 (beta, Radeon on RADV) repeat the hardware test.

A throwaway branch, `spike/s0`. Its code is **not merged**. What it finds is written into `PLAN.md` §11 (with the date) and into M0.1's crate versions.

| # | Step | Proves | Size |
|---|---|---|---|
| S0.1 ✓ | On Ubuntu 26.04 with its own `rustc` 1.93 and `cargo` (from apt, no rustup): pick versions of `ffmpeg-next`, `wgpu`, `winit`, `cpal`, `serde`, `serde_json` that build together with `rust-version = "1.93"` against `libavcodec-dev` 8.0. Run `cargo vendor` and build `--offline`. | The PPA can build MagPlay | M |
| S0.2 ✓ | Open a 320p fixture with `ffmpeg-next`, decode 100 frames, print their PTS, time base and colour tags. Same for an 8-bit and a 10-bit HEVC clip, and for a real Magvault proxy if one is on the stick. | Decoding works; colour tags are readable | S |
| S0.3 ✓ | On the stick's host, inside sway: a `winit` window, `wgpu` on Vulkan, then forced to GL. Upload a YUV frame and show it. Record the host's GPUs, which one drives the screen, and the driver and Mesa versions. | Both backends work on a real GPU | M |
| S0.4 ✓ | On the stick's host, inside sway: the window under native Wayland with the app id `magplay`: size set and remembered, full screen, a `for_window [app_id="magplay"]` rule placing it right of a terminal; `winit` built with Wayland only; no Wayland session gives an error, not an X11 window. | Native Wayland and the sway rule work (PLAN §2, item 8) | S |
| S0.5 ✓ | On the stick's host: `cpal` plays an 8-channel tone set to the default device through PipeWire (`pipewire-alsa`); read the device's rate, period and latency. Record the sound device. | Sound works; gives the audio clock's latency | S |
| S0.6 ✓ | Pick the overlay's text drawing: a small glyph rasteriser (`ab_glyph`) with a font from an Ubuntu package (`fonts-dejavu-core`, read from its fixed path), or a larger text crate. Draw a timecode and a title with accented letters. | The overlay can draw names in any Latin script; the extra crate is justified | S |

**Done when:** a short note in `PLAN.md` §11 lists the chosen versions, what worked on which host, and the window findings. The spike branch is deleted.

---

## M0. Tooling and skeleton

| # | Step | Tested by | Size |
|---|---|---|---|
| M0.1 ✓ | Workspace: root `Cargo.toml` (members, shared lints, shared dependency versions and features from S0 (PLAN §11, 19 December 2026), `rust-version = "1.93"`, edition 2021), three empty crates, `rustfmt.toml`, `clippy.toml`, `Cargo.lock`, `.gitignore` (`target/`, `fixtures/out/`, `vendor/`) | `cargo build`, `cargo clippy`, `cargo fmt --check` | S |
| M0.2 ✓ | `tests/compliance.sh`: Magvault's measure, ported and narrowed to the coding rulebook §1 list; baseline all zero (`tests/compliance-baseline.txt`, `--update` as Magvault's); the Owners check (the table in `docs/architecture.md` and the baseline name the same measures) | It fails on a planted breach of each kind, then the plant is removed | M |
| M0.3 ✓ | `tests/run.sh fast\|full`, and `tests/hooks/pre-push` (as Magvault's) | Runs clean on the skeleton; the hook stops a push with a Clippy warning | S |
| M0.4 ✓ | CI: GitHub Actions running in an `ubuntu:26.04` container, toolchain from apt (`rustc`, `cargo`, `rustfmt`, `rust-clippy`, FFmpeg `-dev` packages, `libasound2-dev`, `clang`, `pkg-config`: S0 found `cpal` and `ffmpeg-next` need the last three; the suites also need `ffmpeg`, `python3` and `fonts-dejavu-core`), `fast` on every push, `full` on `main`, an `--offline` build from `cargo vendor` | A green run | M |
| M0.5 ✓ | `fixtures/make.sh` and `fixtures/out/manifest.txt`: every clip in PLAN §5, with the block code for the frame number, one tone per channel, the flash and beep every second, broken files. Colour tags are set with the `setparams` filter: with FFmpeg 8.0 the `-color_*` options do not reach the file (S0) | A check in `tests/` reads each clip with `ffprobe` and compares it with the manifest; running the script twice gives the same streams | L |
| M0.6 ✓ | The block-code reader (test support in `magplay-core`): reads the frame number from a decoded frame | Reads every frame of the GOP-1 fixture at 320p correctly | M |
| M0.7 ✓ | The protocol as Rust types in `magplay-core`: `Command`, `Event`, `ErrorCode`, field types (`FrameNumber`, rates as rationals, the timecode string), `serde` renames | Round trip of every command and event in PLAN §4; unknown fields ignored; an unknown command is a `bad_command` value | M |
| M0.8 ✓ | Time types: `TimeBase`, `FrameRate`, `Pts`, `FrameNumber`, frame ↔ PTS conversion with integer rationals | Unit tests at 23.976, 25, 29.97, 50, 59.94, with odd time bases (1/90000, 1/1000, 1001/30000) and non-zero start times | M |
| M0.9 ✓ | `tests/third-party.sh` and `share/third-party.txt`: every crate in `Cargo.lock` with its version and licence, as Magvault's; in the fast suite | It fails when `Cargo.lock` changes and the list does not | S |

**Done when:** `tests/run.sh full` passes in CI, every compliance count is zero (PLAN §7). No hardware test: nothing runs on a screen yet.
**Magvault can:** read the protocol types (if it is ever a Rust host) and plan against them.

---

## M1. Video: open and play, exactly

| # | Step | Tested by | Size |
|---|---|---|---|
| M1.1 ✓ | Log module: stderr and the daily file, Magvault's line format, escaping, 30-day pruning, `--debug` | Unit tests as Magvault's log tests; a log file that cannot be written falls back to stderr | M |
| M1.2 ✓ | Open: probe streams, rate, time base, size, colour tags, frame count, duration; errors `not_found`, `unreadable`, `no_video` | Headless tests on fixtures and the broken files | M |
| M1.3 ✓ | Decode thread: video frames into a bounded queue, YUV planes kept as decoded (8-bit and 10-bit 4:2:0), frames identified by PTS; broken frames skipped, logged, counted | Headless: the frames delivered carry burnt-in numbers 0, 1, 2 … in order, at every rate | M |
| M1.4 ✓ | Clocks: the `Clock` trait, the monotonic clock, `ManualClock` for tests | Unit tests | S |
| M1.5 ✓ | Player state machine: `play`, `pause`, `toggle`, `ended`; applies `Command`s only (coding rulebook §13); `position` limited to 10 a second while playing | Headless with `ManualClock`: the right frame is due at each tick; events in order | M |
| M1.6 ✓ | Binary: the protocol thread, the one stdout writer, `hello`, `ok` / `error` with `id`, `bad_command`, `quit`, exit when stdin closes; the test switch that turns the window off | The first contract transcripts in `tests/contract/` | M |
| M1.7 ✓ | View: `winit` window on Wayland with the app id `magplay`, `wgpu` surface, adapter chosen in the order real GPU on Vulkan, real GPU on GL, software, present mode `Fifo` (coding rulebook §19), `backend` and `software` in `hello`, `no_gpu`, `no_display` | On the stick (both backends); in CI only that the code builds | M |
| M1.8 ✓ | View: YUV textures, the WGSL shader (BT.601 / BT.709, limited and full range, 10-bit; no tags means BT.709 limited), letterboxing, resize | On the stick: colour bars fixtures compared against known values; screenshots at the smallest size and full screen | L |
| M1.9 ✓ | Join core and view: show the frame that is due at each screen refresh; `Space` (`toggle`), `f` and `Esc` (full screen) through the one command path | Headless with `ManualClock`: no frame skipped or repeated at 1× when keeping up; on the stick: a fixture at each rate plays smoothly | M |
| M1.10 ✓ | Smallest window size chosen and recorded in `PLAN.md`; `docs/key-command-parity.md` marks the keys built | Doc check | S |
| M1.11 ✓ | A decode failure during playback: `error` `decode_failed`, `id` null, with `path` and `frame`, once per failure; the last good frame stays; a decode thread that ends without a word is a failure too (PLAN §11, Magvault's H5) | Headless: a source that breaks after two frames; a source that cannot start; the loop sends it once | S |

**Hardware test (current stage: the roaming stick now, host recorded):** each rate's fixture and a real Magvault 320p proxy, Vulkan and GL, under sway; smoothness by eye, first frame time and CPU while playing. Report in `docs/tests/`.
**Done when:** a fixture plays smoothly and `position` counts frames correctly (PLAN §7). **Done, 23 December 2026:** `docs/tests/2026-12-m1-stick.md` (Dell OptiPlex 3060, Intel UHD 630, Vulkan and GL); its findings 1 to 3 fixed the same day, finding 4 (GL at 59.94 fps took 24 % of a core, Vulkan 8 %) goes to M3.8.
**Magvault can:** start `magplay`, `open` the selected clip's proxy, play, pause and show it beside the Logging screen, with no sound yet.

---

## M2. Sound, and picture and sound in step

| # | Step | Tested by | Size |
|---|---|---|---|
| M2.1 ✓ | The channel list: every channel of every audio stream, flat numbers, layout names; `audio` in `opened` | Headless: 2-, 4- and 8-channel fixtures and the 4-, 8- and 12-mono-stream files give the expected list; over 16 channels, the first 16 and `channels_total` (PLAN §11, Magvault's H1) | S |
| M2.2 ✓ | Audio decode: `swresample` to `f32` at the device rate, per stream, kept apart (never downmixed) | Headless: each channel's tone is found at its frequency | M |
| M2.3 ✓ | The audio sink trait, `NullAudioSink`, and the preallocated ring between decoding and the callback (a ring crate if needed, justified in its commit, coding rulebook §11) | Unit tests; a check that the callback path does not allocate (a counting allocator in the test) | M |
| M2.4 ✓ | The mixer: chosen channels, `mix` and `lr` (left, right, left… in camera order; one channel on both sides; PLAN §11), volume 0–2, mute; the `audio` command; `Shift+M` | Headless with `NullAudioSink`: the tones heard on each side are the ones chosen | M |
| M2.5 ✓ | The `cpal` device; underruns counted and logged outside the callback; `no_device` plays silent on the monotonic clock | On the stick; headless for `no_device` | M |
| M2.6 ✓ | The audio clock as master while sound plays at 1×; hand-over to the monotonic clock on mute, pause and other rates, with no jump in `position` | Headless with both clocks: no jump at a hand-over | M |
| M2.7 ✓ | Meters: per channel, computed in the callback, passed out without locks; drawn in the view | Headless: levels match the fixture's tones; on the stick: screenshots of the 8-channel meters | M |
| M2.8 ✓ | The sync test: flash frames and beeps within one frame over a minute (PLAN §5) | Full suite | M |

**Hardware test (current stage: the roaming stick now, host recorded):** sound through PipeWire, an 8-channel clip and a 4-mono-stream clip, each channel alone, `lr`, mute; the flash and beep by eye and ear; a real proxy with camera sound.
**Done when:** the flash and beep test passes (PLAN §7). **Done, 23 December 2026:** `docs/tests/2026-12-m2-stick.md` (Dell OptiPlex 3060, PipeWire 1.6.2, by ear on headphones). Its finding 1 (sound decoded again from the file's start on every resume and on `open` at a frame) is for M2.2 and M2.6 to fix; finding 2 (21 to 24 % of a core with sound) goes to M3.8.
**Magvault can:** hear the clip, choose the channels (Q11), and show the meters.

---

## M3. Seek, step, cache, shuttle forward, timecode, overlay

| # | Step | Tested by | Size |
|---|---|---|---|
| M3.1 ✓ | Seek by frame: to the keyframe at or before, decode forward to the target PTS; `seek` with `frame` and `seconds`; `open` with `frame` | Headless: seek to N shows the frame whose burnt-in number is N, at GOP 1, 25 and 250, and at every rate | M |
| M3.2 ✓ | The frame cache, bounded by bytes, around the current position | Unit tests on its bounds; headless: a step back inside the cache decodes nothing | M |
| M3.3 ✓ | `step` ±N; `←` `→`, `Shift+←` `Shift+→` (one second at the clip's rate, rounded); `k` held with `j` / `l` | Headless across GOP edges; clamped at frame 0 and the last frame | M |
| M3.4 ✓ | Shuttle forward: `rate` 1, 2, 4, 8; `l`; `k`; frames skipped above 1×, never behind the clock; sound muted above 1× | Headless with `ManualClock`: frames shown rise and keep up with the clock | M |
| M3.5 ✓ | Timecode: from the file's tag, else `start_tc`, else none; drop-frame at 29.97 and 59.94; `tc` in `position`; `seek` by `tc` | Unit tests at every boundary (coding rulebook §16); the fixture with a tag and the one without | M |
| M3.6 ✓ | The overlay: timecode, frame and count, time, speed, title, meters; `Shift+O`; the `overlay` command; text drawn as chosen in S0.6 | On the stick: screenshots at the smallest size and full screen; a title with accented letters | L |
| M3.7 ✓ | `loop` | Headless: the frame after the last is frame 0 | S |
| M3.8 ✓ | Measure the targets (PLAN §2) in a release build on the roaming stick, on a host with a real GPU (named in the report); fix what misses. First look (M1's test, 23 December 2026): Vulkan 8 to 14 % of a core, GL 12 % at 25 fps and 24 % at 59.94 fps, over the 15 % target; GL's texture uploads are the first suspect. With sound (M2's test): 21 to 24 % on Vulkan at 25 and 29.97 fps, part of it the resume-from-zero since fixed. **Measured on the stick, 24 December 2026** (`docs/tests/2026-12-m3-stick.md`): open 25 ms (met); step back in the cache 9 ms (met); seek worst 126 ms on `25-g250.mp4`'s 10-second GOP (missed; on a real proxy, keyframe each second, under 80 ms: met); CPU with sound at 25 fps 21.8 % Vulkan / 23.1 % GL, 10.5 % with the overlay hidden; at 59.94 fps 40.7 % / 44.0 %, 29 % hidden; paused 4.3 %. Fixed the same day: the meters asked for a redraw at every vertical blank while a bar fell (the ten points of the overlay, and M2's 21 to 24 %), now every 100 ms; the sound thread's 2 ms wake-ups while stopped and the loop's 4 ms ticks at rest (the 4 % paused). Still open: 59.94 fps at 29 % with nothing drawn but the picture (decode and upload per frame; a `perf` profile on the stick is the next step), and whether the seek target applies to a 10-second GOP, which no proxy has (owner). **Measured again with M4** (24 December): 25 fps with sound 15.9 % Vulkan / 17.4 % GL (the overlay's block set with a rounding a pixel: nine times faster since, `7f71073`); 59.94 fps 43.0 % / 27.2 % hidden; paused 1.4 %; seeks on the real proxies, which keep a keyframe every ten seconds, 130 to 185 ms to the last frame of a GOP (frame threading since, `96140e8`). **Second round, 24 December 2026, met** (`docs/tests/2026-12-m4-stick.md`, commit `57d8a45`): seek worst of five on `25-g250.mp4` 70 ms Vulkan / 62 ms GL (126 ms with `MAGPLAY_DECODE_THREADS=1`); to the last frame of a GOP on the real proxy 68 / 72 ms (131 to 158 ms with one thread); open 21 / 23 ms; step back 2 / 3 ms; CPU with sound at 25 fps 11.3 % / 12.6 %, 9.5 % / 10.1 % hidden; at 59.94 fps 31.8 % / 33.5 %, 27.3 % / 27.8 % hidden (the overlay's block is still set every frame, 8.8 % of the samples); paused 1.4 %. Repeated on the ThinkPad (alpha) and the 705 G4 (beta) | The numbers in the test report | M |

**Hardware test (current stage: the roaming stick now, host recorded):** seek and step on real proxies, shuttle at each speed, the overlay at both sizes, the timing table. **Handed to the stick on 24 December 2026:** `docs/prompts/m3-stick-check.md` (M3.1 to M3.7 built and checked headless or on software sway; M3.8 is the stick's measurement). The overlay at 160×90 covers most of the picture: the owner decides (prompt §1.6). **Tested 24 December 2026, FAIL** (`docs/tests/2026-12-m3-stick.md`): every step works by command and by key; three findings, all fixed the same day in the cloud session (the picture frozen past the end of the cache after a seek; sound 160 to 190 ms late after a seek while playing; `frame N on screen` not said for the first frame of an open at the same number), the owner's overlay decision built, the targets' CPU suspects fixed; the stick runs the targets again with M4 (`docs/prompts/m4-stick-check.md`).
**Done when:** the seek and step tests pass at every GOP, and the targets are met (PLAN §7).
**Magvault can:** log properly: the logger moves through a clip by frame and by second, shuttles, and reads the timecode.

---

## M4. Reverse, the host's controls, errors, headless mode

| # | Step | Tested by | Size |
|---|---|---|---|
| M4.1 ✓ | Reverse at −1 and −2 from the cache, decoding the previous GOP when it runs out; `j` | Headless: frames in falling order across GOP edges at GOP 1, 25 and 250; none behind the clock | L |
| M4.2 ✓ | `key` events for every key MagPlay does not own; the `keys` command; MagPlay's key names and the Shift rule (PLAN §4), mapped from `winit`'s in one module | Contract transcripts; on the stick: Magvault's Logging keys reach the host | M |
| M4.3 ✓ | `window`: `fullscreen` and `size`; the app id `magplay` is set; a `for_window [app_id="magplay"]` rule places it under sway (on the stick). Under GNOME: on the first Ubuntu Desktop test machine | Contract transcripts; on the stick | M |
| M4.4 ✓ | The state file (`format: magplay-state/1`): the window's size, written by temporary file and rename. Only a size the person chose is kept: under a tiling compositor the window's size is the compositor's, and is not saved (S0) | Round-trip test; a broken file gives defaults and a warning | S |
| M4.5 ✓ | Errors and exit codes complete: every code in PLAN §4 reachable and in a transcript; exit codes written into PLAN §4 | Contract transcripts | M |
| M4.6 ✓ | Headless mode (no window, and no sound device: `--headless` never sends `no_device`, so a host's transcript is the same on every machine; decided at M2.5) for hosts' tests: a documented switch, no window, null sound, the same events (built on M1.6's test switch) | Contract transcripts run in headless mode | S |
| M4.7 | With the Magvault team: a Magvault test drives MagPlay end to end in headless mode | Magvault's test passing against a MagPlay build | M |

**Hardware test (current stage: the roaming stick now, host recorded):** reverse on real proxies; the Logging screen driving MagPlay with keys from both windows; the window placed by a compositor rule on its app id.
**Done when:** Magvault can drive it end to end from a test (PLAN §7).
**Magvault can:** everything in its Phase 8 needs from a player.

---

## M5. Packaging and the host authors' docs

| # | Step | Tested by | Size |
|---|---|---|---|
| M5.1 ✓ | `debian/`: source package with vendored crates; `debian/copyright` in Debian's machine-readable format, made from `share/third-party.txt`, with the GPLv3+ terms of the binary in its `Comment:` (PLAN §11, licence review §3); `NOTICE` installed in `/usr/share/doc/magplay/`; built with 26.04's Rust 1.93 offline; build-depends on `clang`, `pkg-config`, `libasound2-dev` and FFmpeg's `-dev` packages; depends on FFmpeg's libraries, the Vulkan loader, ALSA (`pipewire-alsa`), `fonts-dejavu-core` (S0.6) | `sbuild` or `pbuilder` with no network, as Launchpad. **Built 24 December 2026** with `dpkg-buildpackage` offline in the cloud session's Ubuntu 26.04 chroot (`tests/debian.sh`, in the full suite where `dpkg-buildpackage` is installed; lintian quiet); `sbuild` as Launchpad does is the owner's at M5.2, with the maintainer's address | L |
| M5.2 | Before the first public upload: a lawyer's answers to the licence review's questions L1 and L3 to L6, recorded in `PLAN.md`. Then: Into Magvault's PPA (from its Phase 9), with version numbers in line with Magvault's | The package builds on Launchpad | M |
| M5.3 ✓ | Manual page `magplay(1)`: switches, files, the log, exit codes, the app id, and an example sway rule for hosts that place it | `man ./magplay.1` reads correctly | S |
| M5.4 ✓ | `docs/protocol.md` for host authors: PLAN §4 moved there, with examples from the transcripts | The transcripts and the doc agree (a check script) | M |
| M5.5 | Clean install on Ubuntu 26.04 (a fresh install on the roaming stick, or a clean VM), play a Magvault proxy, uninstall | Hardware test report | S |
| tune | Performance tune run: where the window thread's 2 ms a frame goes (`perf` by library on the stick), frame threading's cost at 1× against what it buys on a one-second GOP, the log's, the size's and the overlay's shares; the changes follow from the numbers (`docs/prompts/perf-tune-stick.md`). Done in the cloud ahead of it: the overlay's block one byte a pixel (`d634ea7`); headless costs measured (2.9 % at 25 fps, 5.9 % at 59.94, one thread) | `docs/tests/2026-12-perf-tune-stick.md` | M |
| audit ✓ | Security and maintainability audit (`docs/audits/security-maintainability-20261224.md`): four faults fixed (a thread count that took the machine's memory, a title wider than a texture, a panic leaving the window open, exit 101), Magvault's measures compared and two added, hostile lines in the suite | `tests/hostile-lines.sh`; the compliance measures at zero | M |
| M5.6 ✓ | `docs/proxy-spec.md` (corrected from Magvault's answer the same day, its D58: the displayed shape, the range tag, the audio split; the checker takes `--source`), what a proxy must be for MagPlay (container, picture, keyframes, sound, timecode), each rule with its reason and its check, and the ffmpeg lines that meet it in Magvault's profiles' terms; `tests/proxy-check.py FILE` checks a file against the rules with ffprobe, for Magvault's encoder tests and for a proxy that plays badly. Written 24 December 2026 when M4's test found the real proxies keep a keyframe every ten seconds and the owner had Magvault adjust them | `tests/proxy-check.sh`: the sheet's line makes a proxy the checker passes, and the checker fails a long GOP and a stereo stream | S |

**Done when:** installs on a clean Ubuntu 26.04 and plays a Magvault proxy (PLAN §7).
**Magvault can:** depend on the `magplay` package (Q15).

---

## Risks

| Risk | What it would do | How the plan meets it |
|---|---|---|
| The crates cannot all build with Rust 1.93 | No PPA, or older crates | Cleared by S0.1: all build offline with 1.93.1 (PLAN §11). Upgrades are checked against 1.93 by CI |
| Wayland gives a program no window position and no always-on-top | The window cannot place itself | Decided: native Wayland only; size remembered; GNOME's snapping on the desktop, a sway rule on the app id `magplay` on Magvault's logging stations (PLAN §2, item 8) |
| Behaviour differs between GNOME and sway (full screen, resize, focus, keys) | A bug seen only on one of them | Both are targets (PLAN §2, item 8); sway is tested on the stick from S0; GNOME waits for an Ubuntu Desktop test machine (none at pre-alpha) |
| Vulkan on a real GPU proven with a still frame only | A bug with moving or 10-bit video shows up late | The spike draws correctly on RADV (PLAN §11, 19 December 2026). The M1 hardware test runs moving video on Vulkan; Intel and NVIDIA GPUs when the stick is docked into one |
| GL fallback or Vulkan missing on a logging machine | No picture (`no_gpu`), or software rendering at about three cores (S0) | MagPlay prefers any real GPU over software (PLAN §11); `hello` says when it draws in software, so the host can warn |
| Audio latency is unknown or changes when PipeWire changes period | Picture and sound drift | S0.5 measures; M2.6 reads latency from the device; the sync test |
| Frame pacing at 23.976 or 29.97 on a 60 Hz screen | Uneven motion | Expected (3:2 cadence); the frame due is always the one shown (headless tests); checked by eye on the stick |
| Overlay text needs a crate and a font | One more dependency and a package dependency | Cleared by S0.6: `ab_glyph` and `fonts-dejavu-core` |
| `winit` renames keys between versions | The `key` event's names change: a protocol break | MagPlay names its own keys (PLAN §4, agreed with Magvault), mapped from `winit`'s in one place (M4.2) |
| The stick's first host is an old ThinkPad; the logging station is AMD (RADV) | Driver problems on RADV show up only at beta, unless the stick is docked into an AMD machine sooner | The stick has been docked into an AMD machine (ThinkPad L14 Gen 4) and the spike ran on RADV; run the M1 hardware test on an AMD machine too; the ThinkPad (alpha) and the 705 G4 (beta) run the full hardware test first thing on arrival |
| The stick is slow storage, and an old laptop's CPU may be slow or throttled | Builds are slow; timing figures are low | Timing figures always name the host; the targets are judged on a host like the logging machines |
| sway on NVIDIA, if the stick is docked into an NVIDIA machine | sway's authors do not support NVIDIA's own driver (`--unsupported-gpu`); Mesa's NVK is the open alternative | Mesa's drivers, NVK included, go on the stick; NVIDIA's own driver only with the owner's yes |
| Long GOPs (HQ proxies, other sources) | Slow seeks and fewer frames in reverse | Allowed by PLAN; the fixtures at GOP 250 measure it |

## Not in this plan

Anything PLAN §2 lists as not in version 1. Work on Magvault's side (its Logging screen, its tests) is Magvault's plan; this plan only lists where the two meet.
