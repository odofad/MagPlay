# MagPlay plan

Written 18 December 2026, when the repository was created. The owner decided on that day that Magvault's Logging screen needs a light playback window. It is to be written in Rust, using up-to-date graphics (Vulkan) and FFmpeg, and kept in its own repository so that Magvault's sister projects can use it too. This plan is the starting point for the agent that builds it.

## 1. Goal

A small player that another program starts, tells what to play, and listens to. One window, one clip at a time, frame-accurate, with every audio channel. A logger watching a clip should never wait for it and never wonder which frame they are on.

**First user:** Magvault's Logging screen (Magvault PLAN, Phase 8). The logger moves through a mag's clips in a terminal UI, and MagPlay shows the selected clip beside it. The logger's keys work in both windows: keys pressed in MagPlay's window that it does not use are passed back to Magvault (section 4).

**Later users:** the Library sister project (browsing, clip lists), and anything else that needs "show this clip, exactly".

## 2. Requirements

**Must, in version 1**
1. **Play local files** that FFmpeg can decode. The main target is Magvault's proxies:
   - 320p H.264 in MP4, at the source's exact frame rate (interlaced sources become progressive at the same frame count);
   - every audio channel of the source kept, never downmixed; possibly in several audio streams (cameras often record 4 mono tracks);
   - optional HQ proxies in H.264 or HEVC, as the project chose (Magvault's example profile is HEVC, 8-bit; 10-bit HEVC must still play), shown as SDR.

   What Magvault's proxies hold is in Magvault's `docs/magplay-answers.md` (Q1): AAC audio, one stream per source stream; interlaced sources made progressive one frame per frame (50i becomes 25p); from Magvault's Phase 8, a keyframe every second rounded up to whole frames and colour tags on every proxy.
2. **Exact frame rate:** the clip's own rate, as a rational number (`30000/1001`). No conversion and no dropped or repeated frames when the machine keeps up.
3. **Frame-accurate seek:** "go to frame N" shows frame N. Frame numbers count from 0 at the first video frame.
4. **Step** ±1 frame, and ±N. Stepping back must feel instant: keep a cache of recently decoded frames.
5. **Shuttle (j / k / l):** forward at 1×, 2×, 4× and 8×; reverse at 1× and 2×; pause. Sound plays at 1× forward only; at other speeds it is muted. Above 1× no display can show every frame: MagPlay shows the frame that is due when the screen is ready, skipping the rest, and never falls behind the clock. Reverse at 2× on a long GOP may show fewer frames than forward at 2×.
6. **Audio:**
   - every channel of every audio stream listed as one flat list (stream 0 channel 0, stream 0 channel 1, …);
   - the host or the person chooses which channels are heard, how they map to left and right (default: all mixed to both sides, at equal level), the volume and mute;
   - a level meter per channel in the overlay.
7. **Overlay** (can be turned off):
   - timecode;
   - frame number and frame count;
   - time;
   - speed;
   - a title the host sets;
   - the channel meters.

   Timecode comes from the file's timecode tag if it has one, else from `start_tc` given by the host, else none (frame and time only).
8. **Window:** resizable, the picture always in its aspect ratio (letterboxed). Its size is remembered between runs; its position is the desktop's. Full screen on `f`. **Native Wayland only**, never X11 or XWayland. The window's Wayland app id is fixed as `magplay`, so a tiling compositor can place it by rule. MagPlay runs under the two compositors the suite uses: **GNOME** (Ubuntu Desktop: the logger snaps the windows with `Super+←` / `Super+→` or Ubuntu's Tiling Assistant, once per session) and **sway** (Ubuntu Server logging stations: a rule on the app id puts MagPlay right, nothing placed by hand). Staying on top is the logger's choice, from the window's own menu.
9. **Driven over standard input and output**: JSON Lines, protocol `magplay/1` (section 4). Standard error carries the log only. MagPlay also keeps the log in its own daily files (`$XDG_STATE_HOME/magplay/logs/YYYY-MM-DD.log`, UTC days, Magvault's line format, 30 days kept), whether a host started it or a person did.
10. **Its own keys** in its window (`docs/key-command-parity.md` has the exact values; decided 18 December 2026):
    - `Space` play / pause;
    - `j` `k` `l` shuttle (`j` / `l` again: faster), `k` held with `j` / `l`: one frame;
    - `←` `→` frame step;
    - `Shift+←` `Shift+→` one second: the clip's rate rounded to whole frames (24, 25, 30, 50, 60);
    - `f` full screen, `Esc` leaves full screen;
    - `Shift+M` mute (plain `m` is Magvault's key for marking clips);
    - `Shift+O` overlay (plain `o` is Magvault's Voice-over key).

    The host can turn any of them off. Every other key goes to the host.
11. **Never writes** to the media it plays. Its own state (the window's size) and its log go in `$XDG_STATE_HOME/magplay/`.

**Not in version 1**
- Network sources and streaming: the host copies files locally first.
- Playlists, in and out points, editing, exporting, subtitles, HDR tone mapping, colour management beyond the standard conversion.
- Mac and Windows builds: no Mac build (decided 18 December 2026); Windows is not planned either. MagPlay is built and packaged for Ubuntu 26.04 only.

**Targets**

| What | Target |
|---|---|
| Opening a 320p proxy | under 300 ms to the first frame |
| Seek to any frame (local, 320p) | under 100 ms |
| Step back one frame inside the cache | under 20 ms |
| CPU while playing a 320p proxy | under 15 % of one core |

## 3. Design

**Parts (one Cargo workspace)**
- `magplay-core` (library): opening, decoding, the frame cache, the clocks, audio mixing and the commands. No window. It can run headless, which tests use.
- `magplay-view` (library): the window and drawing: `winit` + `wgpu`. YUV planes are uploaded as textures and converted to RGB in a shader (BT.601 / BT.709 from the stream's colour tags; a file with no tags is BT.709, limited range, because Magvault's proxies are of HD or larger footage), so no CPU colour conversion. Log footage stays log-looking: MagPlay never grades.
- `magplay` (binary): the protocol on stdin and stdout, putting the two together.

Rust hosts can use `magplay-core` and `magplay-view` directly. Every other host uses the binary.

**Libraries**
- Decoding: FFmpeg through `ffmpeg-next`, linked against the system's FFmpeg. Ubuntu 26.04 ships FFmpeg 8.0 (`libavcodec62`); `ffmpeg-next` supports FFmpeg up to 8.0. M0 picks the crate version that builds against 8.0 with Rust 1.93.
- Window: `winit`. Drawing: `wgpu` (Vulkan first, its GL backend as the fallback).
- Sound: `cpal` (ALSA on Linux, which reaches PipeWire through `pipewire-alsa`). Resampling to the device rate through FFmpeg's `swresample`.
- Protocol: `serde` / `serde_json`.

Keep the dependency list short, and justify each new crate in its commit message (`docs/coding-rulebook.md` §11, which lists the crates and why).

**Threads**
- A demux and decode thread fills a bounded queue of decoded video frames and audio samples.
- The audio thread (`cpal`'s callback) pulls samples, mixes the chosen channels, and **is the clock** while sound plays.
- With sound muted, or at a speed other than 1×, a monotonic clock is the master instead.
- The window thread shows the frame whose time has come against the master clock, and reads the window's keys.
- The protocol thread reads stdin and writes stdout.

The threads talk through channels, with no shared mutable state beyond them.

**Seeking and stepping**
- Seek: FFmpeg seeks to the keyframe at or before the target, then decodes forward, throwing frames away until the target frame. Frame N is identified by its presentation time, never by counting packets.
- The frame cache keeps decoded frames around the current position: about 250 at 320p (roughly 70 MB), and fewer at HQ sizes. It is bounded by memory, not by frame count. Stepping back and reverse playback read from the cache and decode the previous group of pictures when they run out.
- Magvault will encode its proxies with a keyframe every second, rounded up to whole frames, from its Phase 8 (today x264's default, up to 250 frames). That keeps every seek short. MagPlay must still work with any GOP, just more slowly.

**Errors**
- A file that won't open, or a stream that won't decode, is an `error` event with a stable `code` and a message. MagPlay keeps running and waits for the next `open`.
- A broken frame inside a playing clip is skipped, logged and counted. Playback carries on.
- MagPlay exits only on `quit`, or when stdin closes: the host died, so it goes too.

## 4. Protocol `magplay/1`

JSON Lines: one object per line, UTF-8. The host writes commands to MagPlay's stdin, and MagPlay writes events to stdout. A command may carry an `id`; the reply event (`ok` or `error`) carries the same `id`. Unknown fields are ignored. Unknown commands get an `error` event. Within `magplay/1` nothing is removed or changes meaning; additions are allowed.

**The protocol itself is `docs/protocol.md`** (moved there at M5.4, 24 December 2026): the commands (`open`, `play`, `pause`, `toggle`, `seek`, `step`, `rate`, `loop`, `audio`, `overlay`, `keys`, `window`, `close`, `quit`), the events (`hello`, `ok`, `error`, `opened`, `position`, `state`, `key`, `closed`), the key names (decided 18 December 2026 with Magvault, its Q8), the error codes (`not_found`, `unreadable`, `no_video`, `decode_failed`, `bad_command`, `bad_value`, `no_device`, `no_gpu`, `no_display`) and the exit codes (0, 1, 2; written in at M4.5, 24 December 2026), each with an example taken from a contract transcript and checked against it by `tests/protocol-doc.sh`. A change to the protocol changes that document and a transcript in the same commit; `magplay/2` is the owner's decision.

## 5. Testing

Follow `docs/testing-guidelines.md` (Magvault's testing guidelines, adapted to a player).

- **Fixtures made by script**, never committed binaries. A script makes short clips with FFmpeg's test sources:
  - the frame number burnt into the picture, as text and as a machine-readable block code that the tests read;
  - each audio channel a different tone;
  - a white flash with a beep on every whole second, for checking picture and sound stay in step.

  It makes them at 23.976, 25, 29.97 (drop-frame timecode), 50 and 59.94, with GOPs of 1, one second rounded up (24, 25, 30, 50, 60: what Magvault's proxies will use) and 250, and with 2, 4 and 8 channels in AAC, including files with 4, 8 and 12 mono streams (the shape of Magvault's proxies since D54). Colour: one clip tagged BT.709, one tagged BT.601, one with no tags.
- **Headless tests** (`magplay-core`, no window):
  - seek to frame N decodes the frame whose burnt-in number is N;
  - stepping back and forth across GOP edges;
  - reverse at −1 and −2 across GOP edges, at every GOP, with the frames shown in falling order and none behind the clock;
  - the channel list;
  - the mixing;
  - timecode maths (drop-frame included);
  - the protocol round trip through the binary, with the window disabled by a test switch.
- **Picture and sound in step:** with a null audio sink, the flash frames and the beeps must line up within one frame over a minute of playback.
- **By hand, on real hardware**, before each release:
  - Vulkan and the GL fallback;
  - on Wayland (the only session MagPlay runs in);
  - the machines of each test stage (testing guidelines §10);
  - a real Magvault proxy;
  - the timing targets in section 2.
- `tests/run.sh fast` (rustfmt, Clippy `-D warnings`, unit, headless and contract tests, the compliance measure) before each commit; `tests/run.sh full` (every fixture, the sync test, a release build) before each push.

## 6. Packaging

Same rules as Magvault (its PLAN D21): Ubuntu 26.04 LTS, the target of the whole suite, Magvault's own PPA (from its Phase 9), with version numbers in line with Magvault's (decided 18 December 2026), built from source on Launchpad with no network, so the source package carries every Rust dependency (`cargo vendor`) and builds with Ubuntu 26.04's own Rust (1.93). The system packages are FFmpeg's libraries, Vulkan's loader and ALSA. Magvault depends on the `magplay` package and starts `magplay` from the PATH.

## 7. Milestones

`docs/build-plan.md` breaks each milestone into steps, one commit each, with its tests and a hardware test at the end (on the machines of the current test stage), and starts with a spike (S0) that proves the crates and the GPU on Ubuntu 26.04.

| # | Milestone | Done when |
|---|---|---|
| M0 | Workspace with shared lints, `rustfmt.toml` and `clippy.toml` (coding rulebook §1), the fixture script, `tests/run.sh fast\|full`, the compliance measure, CI, this plan's protocol as Rust types | `tests/run.sh full` passes on an empty core, every compliance count is zero |
| M1 | Open and play video only, at the exact rate, in a `wgpu` window; `hello`, `open`, `play`, `pause`, `position`, `state`, `quit` | A fixture plays smoothly and `position` counts frames correctly |
| M2 | Sound: the audio clock, channel list, mixing, mute, volume, meters; picture and sound in step | The flash and beep test passes |
| M3 | Seek, step and the frame cache; shuttle forward; timecode and the overlay | The seek and step tests pass at every GOP, and the targets are met on test machine A's own hardware (real GPU) |
| M4 | Reverse, `key` events and `keys`, `window`, the remembered size, errors with codes, headless mode for hosts' tests | Magvault can drive it end to end from a test |
| M5 | Packaging (PPA), a manual page, `docs/protocol.md` | Installs on a clean Ubuntu 26.04 and plays a Magvault proxy |

## 8. How Magvault will use it (for orientation; built on Magvault's side)

- Magvault's Logging screen starts `magplay` on the machine in front of the logger, as the Magvault client, and keeps one player for the whole session.
- When the selection moves, Magvault sends `open` with the proxy's local path, the clip's name as the title, and `play: true` from frame 0: the player follows the selection. It sends no `start_tc` (Magvault keeps no clip timecode), so timecode comes from the file's tag or there is none. A client logging the server's mags fetches the 320p proxy into a local cache through Magvault's gate first, and sends `open` only once the file is complete.
- On `open`, MagPlay keeps the sound choice (channels, map, volume, mute); the speed goes back to 1× when `play` is true, else pause.
- Magvault does not copy MagPlay's standard error; it logs `error` events at WARN and MagPlay's exit. Logging works without MagPlay (missing, `no_gpu` or `no_display`), so Magvault's package only `Recommends` `magplay`.
- Every key MagPlay does not own goes back to Magvault as a `key` event, so a logger can press `b` (B-roll) or `2` (Wide) in either window. MagPlay's own keys avoid Magvault's Logging keys (`docs/key-command-parity.md`); Magvault turns one off with `keys` only if it ever needs it.
- Magvault never asks MagPlay to change a file, and MagPlay never needs to know about mags, projects or clips.
- **The logging station is Magvault's.** On Ubuntu Server, Magvault sets up sway (with the rule on MagPlay's app id), the graphics drivers, PipeWire, fonts, a terminal and automatic login. MagPlay is only the player in it: it ships no compositor, session or station configuration.
- Questions for the Magvault team are in `docs/magvault-questions.md`; their answers are recorded in section 11.

## 9. Working rules

- House style is Magvault's, adapted to a player, in MagPlay's own `docs/`: `design-philosophy.md`, `coding-rulebook.md`, `commit-rulebook.md`, `testing-guidelines.md`, with `glossary.md`, `formats.md` and `key-command-parity.md`. Where they and Magvault's differ, MagPlay's win for this repository; each difference says why.
- Plain, short sentences in docs and messages. This plan is the record: when a decision is made, it is written here with its date.

## 10. Open points (for the owner)

New ones are added here with what each depends on.

- **Lines of text while no clip is open** (asked for by Magvault's designer, 27 December 2026, `odofad/magvault` issue 36): the host gives a few lines that MagPlay shows in place of an empty window (a mag's name, "no clip"). An addition to `magplay/1`, with its line in `docs/protocol.md` and its transcript. Not built before the owner says it is its turn.

## 11. Decisions

- **18 December 2026. Licence:** Apache License 2.0, Copyright 2026 Painted Dog TV (Pty) Ltd. The text is in `LICENSE`, the copyright line in `NOTICE`. FFmpeg is linked dynamically from the system, so FFmpeg's LGPL builds allow it. *(19 December 2026: Ubuntu's FFmpeg is a GPL build; see section 10.)*
- **18 December 2026. House rules:** MagPlay has its own rulebooks and references in `docs/`, adapted from Magvault's (section 9). Additions to the plan from them: the block code in the fixtures' frame numbers (section 5), the fast and full suites (section 5), and the tooling and compliance measure in M0 (section 7). The compliance counts start and stay at zero.
- **18 December 2026. Owner's answers to the open points of the same day:**
  - **Ubuntu 26.04 LTS** is the target for the whole suite. So MagPlay builds with 26.04's own Rust, **1.93** (`rust-version = "1.93"`), which is what Launchpad uses for the PPA with no network; every crate version must build with it. FFmpeg is 26.04's **8.0**.
  - **test machine A** is the hardware test machine (testing guidelines §10). Its details go in the first test report.
  - **MagPlay keeps its own log**: daily files as Magvault's, as well as standard error (section 2, item 9).
  - **Keys:** checked against Magvault's Logging keys, then against common Linux players and editors (mpv, VLC, Kdenlive, Shotcut, DaVinci Resolve). Chosen: `j` `k` `l` as Resolve (again: faster; the other direction goes straight to 1×), `k` held with `j` / `l` for one frame, `f` and `Esc` for full screen, and mute on `Shift+M`, because plain `m` is Magvault's slow-motion key. `docs/key-command-parity.md` has the table and the check.
  - **`Shift+←` / `Shift+→`** step one second at the clip's own rate: its rate rounded to whole frames (24 at 23.976, 25, 30 at 29.97, 50, 60 at 59.94).
- **18 December 2026. The last three open points:**
  - **Reverse at 2× is in version 1** (M4); 2× is the most in reverse (owner, the same day). It reuses the frame cache and decoding a GOP ahead, and sound is muted at that speed. `rate` takes −2 (section 4); `j` pressed again goes to −2× and stays there. Forward stays at 1×, 2×, 4× and 8×.
  - **The name is `magplay`:** the binary `magplay`, the crates `magplay-core` and `magplay-view`, the package `magplay`.
  - **No Mac build.** Windows is not planned either. MagPlay is built, tested and packaged for Ubuntu 26.04 only. The code keeps cheap portability (paths, platform code in one place) but no work goes into other platforms.
- **18 December 2026. Magvault's answers** (Magvault `docs/magplay-answers.md`, at `122d4e8`, to `docs/magvault-questions.md`):
  - **Proxies:** H.264 High 4:2:0 8-bit at 320p, HEVC 8-bit for the example HQ profile, AAC audio with every source stream kept, interlaced sources made progressive one frame per frame. From Magvault's Phase 8 (its D39): a keyframe every second rounded up to whole frames, and colour tags on every proxy (BT.709, limited range, when the source has none). So **a file with no colour tags is BT.709, limited range** in MagPlay, not BT.601 (section 3). The fixtures add the one-second GOPs and tagged and untagged clips (section 5).
  - **Timecode:** Magvault sends no `start_tc`; the file's tag wins, else frame and time only.
  - **Files:** `open` only for complete files; paths are always UTF-8.
  - **Keys:** MagPlay names its own keys, one-to-one with crossterm's, with the Shift rule in section 4. **The overlay moves to `Shift+O`**, because `o` is Logging's Voice-over (Magvault's draft key map, its D39). Magvault's `m` now marks clips (slow motion becomes automatic); `Shift+M` mute still fits. Key forwarding is needed by Magvault's Phase 8; M4's place is fine.
  - **The next clip:** `open` with `play: true` from frame 0; the sound choice and mute are kept; the speed goes back to 1×. The logger chooses channels; MagPlay keeps the choice between opens.
  - **Position** is only shown, never stored; 10 a second is plenty.
  - **Tests:** Magvault's Phase 8 suites drive MagPlay headless (event order, keys from the player's window, Logging without MagPlay). Phase 8 needs M1–M4 with headless mode when it starts; no date yet.
  - **Packaging and logs:** Magvault `Recommends` `magplay`. It does not copy MagPlay's standard error.
- **18 December 2026. Owner's answers to the points left from Magvault's answers:**
  - **Native Wayland only, never X11 or XWayland.** The size is remembered; the position is the desktop's, and the logger places the window once per session; staying on top is the logger's choice from the window's menu. The window has the fixed Wayland app id `magplay`, so a compositor can place it by rule: on the dedicated logging station the terminal goes left and MagPlay right. So `window` takes `fullscreen` and `size` only (section 4; `on_top` and `geometry`'s position are gone before they were built), the state file keeps the size only, `winit` is built for Wayland alone, and a machine with no Wayland session gets the new error `no_display`.
  - **Test stages (Magvault PLAN D43):** pre-alpha (now): the test server as server, the VM on test machine A as client; alpha: the alpha server as server, a real ThinkPad client over a long WAN link; beta: the beta server as server and a dedicated logging station, an HP EliteDesk 705 G4 (AMD Ryzen, integrated Radeon, Vulkan through Mesa's RADV). The test server stays the full test box at every stage. Hardware tests follow the stage (testing guidelines §10).
  - **PPA:** Magvault's PPA (from its Phase 9), with MagPlay's version numbers in line with Magvault's, not MagPlay's own `1.0.0`.
  - **Real proxies:** The owner copies two or three 320p proxies of real footage from the alpha server's mags to test machine A (the alpha server is outside the runner's allowed hosts); the test server's own test proxies may be used too. Neither server has an HQ proxy yet; one must be encoded first.
- **18 December 2026. Test machine A has no GPU passthrough** (owner): the VM's graphics are emulated. Test machine A tests correctness only: the picture is right, the frames and sound are right, both backends start on whatever test machine A's VM offers (likely Mesa's software renderers). Graphics checks on a real GPU, smoothness by eye, and the timing and CPU figures wait for the ThinkPad (alpha) and then the HP EliteDesk 705 G4 (beta). So M3 closes on its tests, and its targets (section 2) are measured and met on the ThinkPad.
- **18 December 2026. Real-GPU checks on test machine A's own hardware** (owner): the real GPU checks run on test machine A itself, on the metal, not in its VM. So there are two places on test machine A: **the VM** (`magvault-client`, emulated graphics) for correctness and for driving MagPlay from Magvault, and **test machine A's host** for the real-GPU checks, smoothness by eye, and the timing and CPU figures. M3's targets are met there again (section 7). The ThinkPad (alpha) and the HP EliteDesk 705 G4 (beta) repeat the hardware test on their own GPUs. Each report records which of the two it ran on, with the host's GPU, driver and desktop.
- **18 December 2026. Test machine A's host** (owner): stock Ubuntu 26.04 desktop (GNOME on Wayland), AMD Ryzen 3 2200G with its integrated Radeon Vega graphics (Vulkan through Mesa's RADV), 16 GB of memory. It is also the console PC of the in-house bot. Its graphics are of the same family as the logging station's (an AMD APU with integrated Radeon on RADV), so its figures are a fair early guide for beta. Tests there leave that desktop as they found it: no windows left open, nothing installed without the owner's yes.
- **18 December 2026. Where MagPlay runs** (owner): MagPlay is just a player in Magvault. Two setups, both on native Wayland: **Ubuntu Desktop** with GNOME, where the logger places the windows with GNOME's snapping or Ubuntu's preinstalled Tiling Assistant (GNOME has no window rules, and its session restore is not in GNOME 50); and **Ubuntu Server** logging stations with **sway**, which places MagPlay by a rule on its app id. The station (sway and its configuration, drivers, sound, fonts, terminal, automatic login) is Magvault's to build and package, not MagPlay's. MagPlay must work under both compositors.
- **19 December 2026. Test machine B replaces test machine A** (owner): test machine A has faulty memory (it corrupted Python on test machine A) and is retired as a test machine. The pre-alpha hardware machine is **test machine B**: Ubuntu Server 26.04 only (no desktop), an Intel 10th-generation CPU and an NVIDIA T400 (Turing). With no desktop, MagPlay runs there under **sway**, the compositor of Magvault's logging stations, so the sway path is tested from S0 and GNOME waits for an Ubuntu Desktop test machine. Nothing from test machine A was measured, so nothing is lost. Test machine B needs sway, a terminal for it (`foot`), PipeWire and the build packages installed, with the owner's yes. The earlier test machine A entries stand as history.
- **19 December 2026. The roaming stick replaces test machine B** (owner): test machine B could not be got going. The pre-alpha machine for development and hardware tests is now **the roaming stick**: a USB stick with Ubuntu Server 26.04 and Claude Code, docked into different machines; first an old ThinkPad. MagPlay runs on it under sway, as planned for test machine B. Every hardware report names the host the stick was docked into; timing figures belong to that host. Docking the stick into other machines (an AMD one for RADV, an NVIDIA one) covers more GPUs with one install. The NVIDIA driver question for test machine B is dropped; it comes back only if the stick is docked into an NVIDIA machine.
- **19 December 2026. Spike S0: the parts work on Ubuntu 26.04** (the roaming stick docked into a Lenovo ThinkPad T530, under sway 1.11). The spike's code was throwaway and is not kept.
  - **Crates**, built offline from `cargo vendor` with Ubuntu's Rust 1.93.1 against FFmpeg 8.0.1, default features off except where noted:
    - `ffmpeg-next` 8.1.0 (`codec`, `format`, `software-resampling`; 9.x was not tried);
    - `wgpu` 31.0.1 (`std`, `vulkan`, `gles`, `wgsl`);
    - `winit` 0.30.13 (`rwh_06`, `wayland`, `wayland-dlopen`; 0.31 is still a beta);
    - `cpal` 0.18.2 (no features);
    - `serde` 1.0.230 (default features and `derive`), `serde_json` 1.0.157 and `ab_glyph` 0.2.33 (default features).
  - **Build:** 268 locked packages, 444 MB vendored, 7 min 18 s for the first build on this host. `cpal` also needs `libasound2-dev`, and `ffmpeg-next` needs `clang`. No X11 crate is built.
  - **Host:** Intel Core i3-2370M, 7.1 GiB of memory, kernel 7.0.0-48. One GPU, Intel HD Graphics 3000 (Sandy Bridge, driver `i915`), drives the 1366×768 panel. Mesa 26.2.4.
  - **Decoding:** 320p H.264, 8-bit HEVC and 10-bit HEVC each gave 100 frames in order with exact PTS and readable colour tags; an untagged file reads as unspecified. No real Magvault proxy was on the stick, so none was tested.
  - **Graphics:** this GPU has no Vulkan driver. Vulkan was tested only on llvmpipe, Mesa's software renderer, so **Vulkan on a real GPU is still unproven**; GL is the result that counts here (OpenGL 3.3). A YUV frame shows with the right colours on both. Drawing a still frame on every refresh took about an eighth of a core on GL and about three cores on llvmpipe. `wgpu` picks llvmpipe by itself over the real GPU on GL (see the next entry). 10-bit frames were decoded but not drawn.
  - **Window:** native Wayland, app id `magplay`, no XWayland started. Full screen works, and `for_window [app_id="magplay"] move right` puts it right of a `foot` terminal. With no Wayland session it stops with an error. A floating window opens at the size asked for, and its size is remembered. A tiled window gets its size from sway, so M4 must not remember a tiled size as the person's choice.
  - **Sound:** 8 channels at 48 kHz (`f32`) through `pipewire-alsa` to the laptop's analogue output (Realtek ALC269VC), with no errors. `cpal`'s default period is 240 frames, with a reported latency of 8.8 ms (median; 5.3 to 10.3). A fixed period of 1024 frames gives 63.6 ms. PipeWire takes 8 channels on a stereo device and folds them down itself, by speaker position, so MagPlay must open the device in stereo and do its own mixing (as M2.4 plans). The owner heard the tones from the laptop's speakers.
  - **Overlay text:** `ab_glyph` with DejaVu Sans Mono from `fonts-dejavu-core`, read from `/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf`. It drew `10:04:12;05` and `Kgalagadi – Ñandú Été` correctly, so no larger text crate is needed.
  - **For the fixtures (M0.5):** with FFmpeg 8.0, `-color_primaries` and `-color_trc` on the command line did not reach the file; the `setparams` filter sets every colour tag.
- **19 December 2026. A real GPU first, the CPU as the fallback** (owner): MagPlay chooses the graphics adapter itself, because `wgpu` takes software Vulkan over a real GPU that has only GL. The order: a real GPU on Vulkan, then a real GPU on GL, then software rendering. The spike tried this order on the T530 and it picks the Intel GPU on GL. Built in M1.7.
- **19 December 2026. What S0 changes in the build plan:** `hello` gains `software`, so a host can warn when the picture is drawn by the CPU (S0 measured about three cores for that). Only a window size the person chose is remembered, never one a tiling compositor gave. CI and the package need `clang`, `pkg-config` and `libasound2-dev`. Fixtures set colour tags with `setparams`. Vulkan on a real GPU is still unproven: the stick goes into a machine with a Vulkan-capable GPU before the M1 hardware test.
- **19 December 2026. Brought in line with Magvault at `91f97e0`:** Magvault's house rules grew after MagPlay's were adapted (18 December). MagPlay now has, as Magvault: `docs/architecture.md` with the **Owners table** (one owner per thing; the compliance script checks the table), a **pre-push hook** (`tests/hooks/pre-push`, M0.3), the **third-party list** (`share/third-party.txt` from `Cargo.lock`, checked by `tests/third-party.sh`, new step M0.9), reference copies changed only through `--update`, and **no commits to `main` during an open hardware test**. The comparison also found the FFmpeg licence point in section 10.
- **19 December 2026. Vulkan on a real GPU works** (the roaming stick docked into a Lenovo ThinkPad L14 Gen 4, under sway 1.11). The S0 spike was run again; its code is still not kept.
  - **Host:** AMD Ryzen 5 PRO 7530U, one GPU, its integrated Radeon (RADV RENOIR, driver `amdgpu`, kernel 7.0.0-48), Mesa 26.2.4, on the laptop's own 1920×1080 panel.
  - **Picture:** a still frame of 320p colour bars (BT.709, limited range) showed on Vulkan and on GL, tiled and full screen. Screenshots at full screen were within 3 levels of 255 of FFmpeg's own conversion, at 45 points. The adapter order above picked the Radeon on Vulkan.
  - **Present mode:** `wgpu`'s default configuration takes the first mode the driver lists. RADV lists `Mailbox` first, which does not wait for the screen: about 1,500 frames a second and 47 % of a core. With `Fifo`, Vulkan drew 60 a second at 8 %; GL, which offers only `Fifo`, at 11 %. So MagPlay sets `Fifo` itself (coding rulebook §19, M1.7).
  - **Not tested:** moving video, 10-bit drawing, a real Magvault proxy. These wait for the M1 hardware test.
- **19 December 2026. Owner's decisions on Q20 and Q21** (after Magvault's answers, `fde50d2`):
  - **Q20, audio in Magvault's proxies: option B, for every job** (320p, HQ and custom). Every audio stream of three or more channels becomes one mono AAC stream per channel, in the source's order; mono and stereo streams stay as they are. Magvault builds the split from the channel counts it stores at ingest. **Every 320p proxy is re-encoded once**, together with Phase 8's other proxy changes (a keyframe every second, colour tags), with a new command that requeues every 320p job at once; the 12-channel clips that failed are retried after the fix. This is Magvault's code. For MagPlay: nothing changes in the code (its flat channel numbers stay the same), and the fixtures gain a clip shaped like the new proxies, 8 mono AAC streams (test session, `fixtures/`).
  - **Q21, functions over 60 lines:** the count stays at zero, but a written reason in place, `§22 allowed: <why>` on the line before the function, excuses 61 to 100 lines. The reason says what splitting would lose; a long `match` over commands, keys or fields is made a table instead. Over 100 lines always fails. The test session changes the measure, coding rulebook §1 and §22 in one commit.
- **19 December 2026. libzvbi is not a concern** (owner): the GPL-2-only files in `libzvbi`, which Ubuntu's `libavcodec` links (licence review, F6), are not a problem for MagPlay. No letter goes to zvbi's maintainers, and it is not a question for a lawyer. The rest of the licence point (section 10) stays open.
- **19 December 2026. Licence of the binary package** (owner, adopting the licence review's recommendation, option A; `docs/audits/licence-review-20261219.md`): MagPlay's **source stays Apache-2.0**. The **binary package**, linked against Ubuntu's FFmpeg (built with `--enable-gpl`, GPL-2+), is offered **as a whole under the GNU GPL version 3 or later**; GPL version 2 cannot apply, because MagPlay and several of its crates are Apache-2.0. This replaces the 18 December note that FFmpeg's LGPL builds allow any licence. The README says so. In M5, `debian/copyright` in Debian's machine-readable format states it in its `Comment:`, made from `share/third-party.txt`; every crate is vendored in the source package, which is the corresponding source; MagPlay depends on Ubuntu's FFmpeg and never bundles it. Before the first public PPA upload, a lawyer answers the review's questions L1 and L3 to L6 (L2, libzvbi, was set aside by the owner). Magvault's About page should call Ubuntu's FFmpeg GPL-2+, not "LGPL-2.1+ or GPL" (for the Magvault team).
- **19 December 2026. Where the code is written** (owner): by the **cloud session**, not on the stick. The cloud workspace runs another Ubuntu and cannot reach rustup's servers, so it builds in an **Ubuntu 26.04 chroot** made from Ubuntu's own archive: Rust 1.93.1 and FFmpeg 8.0.1, the stick's and the PPA's exact versions. The fast suite passes there (`3af6c04`). The stick keeps the test steps (scripts, fixtures) and the hardware tests. `docs/prompts/m0-m1-code.md` says how to set up such a workspace.
- **20 December 2026. Magvault's D54 replaces Q20's option B** (Magvault's owner; `docs/magplay-answers.md` section G, at `a3afcd5`): **every channel of every audio stream becomes its own mono AAC stream**, in the source's order, stream by stream and channel by channel; **stereo streams are split too**, mono streams stay. The same in 320p (48k per mono stream), HQ and custom jobs. The split comes from the channel counts ffprobe recorded at ingest, never from a layout label. Why: professional cameras record each channel as its own input, and CH1 and CH2 are usually two microphones, not left and right. With Magvault's Phase 8 proxy changes; every 320p proxy is then re-encoded once (D53). Until then, old proxies still lose channels, and clips with a 12-channel stream stay failed in their 320p job.
  - **For MagPlay:** a new proxy has exactly as many audio streams as its source has channels, all mono, and flat channel number *n* is the camera's CH*n*+1. Nothing changes in the code: the flat list already spans streams (PLAN §2, item 6). M2 decodes and resamples each stream on its own, up to 16 mono streams in one clip, and the channel list's `layout_name` is `mono` for each. A true stereo pair is two mono streams, heard as a pair with `lr` (below). Old proxies and HQ files made before Phase 8 still come with stereo and multichannel streams, and MagPlay plays them the same way.
  - **Fixtures** (test session, `fixtures/`): the planned 8-mono-stream clip, plus one with 12 mono streams, the count that has no proxy today.
- **20 December 2026. What `lr` does** (owner: "the same order as what the camera had"): with `map: "lr"`, the chosen channels go left, right, left, right… **in camera order**, that is by flat channel number, whatever order the `audio` command lists them in; each side mixes its channels at equal level. So `channels: [0, 1]` and `channels: [1, 0]` both play CH1 left and CH2 right, and `[0, 1, 2, 3]` plays CH1 and CH3 left, CH2 and CH4 right. One chosen channel plays on both sides *(owner, 20 December 2026, Magvault's H2: soloing a channel means hearing just that one, and one ear is tiring on headphones)*. *(Cloud session, 23 December 2026, M2.4: "equal level" is one gain for every channel on a side, 1/√n for n channels, so n together are no louder than one; the owner may change it.)* This fixes the meaning of a word already in `magplay/1`; nothing is removed or changed. *(Owner, later the same day: MagPlay plays every channel as mono, `mix` to both sides, by default, and the host app decides which channels are heard and whether to ask for `lr`. MagPlay never chooses `lr` itself.)*
- **20 December 2026. Magvault's third round** (`docs/magplay-answers.md` section H at `7b5137f`; Magvault's PLAN D56):
  - **H1:** D54 holds for HQ and custom jobs. Channel *n* is the source's channel *n*+1, counted stream by stream; silent channels are kept (a Sony XAVC-I proxy has 8 mono streams, several silent). 16 covers every camera format Magvault knows. **A clip with more than 16 channels opens with the first 16**, never refused: `opened` lists 16 and gives `channels_total`, and the log says so (M2.1). Adding `channels_total` is an addition to `magplay/1`.
  - **H3 (owner):** no close event. Logging ends MagPlay with `quit`.
  - **H4:** nothing clashes. Logging shows a note for `software: true`, carries on without the player on `no_display` or `no_gpu`, and logs exit 2 as its own bug.
  - **H5 (owner): a decode failure during playback goes to the host**, once per failure, as `error` with code `decode_failed`, `id` null, and `path` and `frame` (an addition to `magplay/1`). The picture stays on the last good frame. Logging fetches the proxy again, and reports to serve only if the fresh copy fails too. Built in M1.11.
  - **H6:** Magvault's About page lists FFmpeg as "GPL-2.0+ (Ubuntu)".
- **20 December 2026. The window's close button** (owner): MagPlay never closes itself; the host program closes it (`quit`, or closing its side). A close request from the desktop (the title bar's ×, sway's kill binding) is logged and ignored, as built in M1.7 (`759f534`). The host is not told of it today; telling it would be an addition to `magplay/1`, and is the owner's call if wanted.
- **20 December 2026. The smallest window size is chosen on the stick** (owner): M1.10 is done by the stick session, by eye in the real sway session, with the picture (and, once built in M3.6, the overlay) still readable. It records the size here, and the cloud session sets `MIN_SIZE` in `magplay-view/src/window.rs` to it.
- **23 December 2026. The smallest window size is 160×90** (owner, on the stick; M1.10): judged by eye in sway on a 1920×1080 screen at scale 1 (Dell OptiPlex 3060), with `sync.mp4` playing in a floating window set to 640×360, 480×270, 320×180, 240×135 and 160×90. The picture and its burnt-in frame number were readable at every size, so the placeholder `MIN_SIZE` of 160×90 logical pixels stands, and no code changes. sway draws a floating window's title bar inside the size asked for; the floor is MagPlay's own inner size. The overlay (M3.6) is judged at this size when it exists. Report: `docs/tests/2026-12-m1-stick.md`.
- **24 December 2026. The overlay shows fewer lines in a small window** (owner, on the stick; M3.6, §1.6 of the M3 stick check): at 160×90 the five lines covered most of the picture. Below about 180 pixels of window height the overlay shows only the timecode (the frame, `frame N / count`, when the clip has none) and the speed; at 180 and more, every line. The meters stay. Judged by looking at `sync.mp4` playing in a 160×90 floating window. Report: `docs/tests/2026-12-m3-stick.md`.
- **24 December 2026. Reverse at the start** (cloud session, for the owner to confirm; M4.1): playing backwards into frame 0 pauses there (`position` with `rate` 0, then `state` `paused`), as play forward ends at the last frame; with `loop` on it goes round to the last frame. `rate` −1 or −2 asked at frame 0 while paused starts from the last frame, as `play` after the end starts from frame 0. `j` from pause or any forward speed is −1×; from −1× it is −2× and stays (the 18 December decision above).
- **24 December 2026. How a tiling compositor is told** (cloud session, for the owner to confirm; M4.4): `winit` does not say whether the compositor tiles, so the window's first two seconds tell. A size other than the one asked for that comes within them is the compositor's: it tiles, and no size is remembered that run. After them, a new size is the person's (or the host's, by `window` `size`) and is remembered when the window is neither full screen nor maximized. The state file is written as MagPlay ends, when the size changed. GNOME's half-screen snaps (`Super+←`) are not told apart from the person's own resize; a size snapped that way is remembered and asked for again next time, where a floating desktop grants it. The stick checks the sway side; GNOME waits for the first Ubuntu Desktop test machine.
- **24 December 2026. The package builds** (cloud session; M5.1): `debian/` with every crate vendored, `debian/copyright` written by script in DEP-5 with the GPL-3+ terms of the binary in its Comment (the 19 December decision), built offline with Ubuntu 26.04's Rust by `dpkg-buildpackage` in the session's chroot, lintian quiet. Two things wait for the owner before any upload (M5.2): the maintainer's name and address in `debian/control` and `debian/changelog` (`example.invalid` until then) and the version number in line with Magvault's; and the lawyer's answers of the licence review.
- **24 December 2026. The tune run's outcome** (`docs/tests/2026-12-perf-tune-stick.md`; the changes follow the numbers, as the run was meant to): (1) backwards, the group before is decoded ahead while the cache serves, so a steady reverse no longer waits four to five frames at every group's edge (`023520e`); (2) the decoder runs on one thread by default, since on a one-second GOP a seek is 30 to 44 ms on one thread and threads cost 0.7 to 1.6 points of a core at 1×; `MAGPLAY_DECODE_THREADS` stays for measurements; (3) not done, recorded: the window thread's avoidable parts (a command encoder reset's `memset` in anv every frame, 8 % of the thread; a staging buffer allocated per upload, 2 %) are about a point of a core at 59.94 fps and the rest of that thread is the driver's and the kernel's; the sound output's 2 % is PipeWire's ALSA plugin; the decoder's 13 % at 59.94 is FFmpeg's. The 25 fps target (15 %) holds on a real proxy (15.8 % → about 15 % on one thread), the overlay costs 0.5 points there.
- **24 December 2026. A performance tune run** (owner): after the targets were met, where the time goes and what each change buys, on the stick (`docs/prompts/perf-tune-stick.md`; the report decides the changes). Known from the cloud's headless measurements: decoding, the player loop and the mixing cost 2.9 % of a core at 25 fps and 5.9 % at 59.94 on one thread, frame threading about a fifth more; so most of the stick's 9.4 % and 27 % with the overlay hidden is the window's thread, about 2 ms of CPU a frame, which the run's `perf` by library is to place. Ahead of it the overlay's text block became one byte a pixel with the colour in the shader (`d634ea7`). The new D58 proxies are used when they are on the stick.
- **24 December 2026. Security and maintainability audit** (cloud session, the owner's ask; `docs/audits/security-maintainability-20261224.md`): no way found for a host line or a media file to make MagPlay run code, read a file it was not given or write outside its log and state file; four faults fixed the same day (`MAGPLAY_DECODE_THREADS` bounded to 16; a title wider than the GPU's largest texture is cut to the window; a panic on any thread closes the window and is exit 1, written to the log); Magvault's compliance measures compared, `dated_comments` and `programs_started` added and 26 comments stripped of their history; `tests/hostile-lines.sh` in the suite. **The owner decided the same day: a field MagPlay does not know, in a command it does, stays passed over** (no error, no log line; a missing or wrong known field is still `bad_value`, an unknown command `bad_command`), so an older MagPlay plays on under a newer host; the rule, its reasons and what a host author does instead are `docs/protocol.md` section 7, with the transcript `unknown_fields`.
- **24 December 2026. The targets are met on real hardware** (the stick's second M4 round, `docs/tests/2026-12-m4-stick.md`; M3.8 done): on the OptiPlex 3060 (i5-8500, UHD 630), open 21 ms, seek 70 ms at worst on a 250-frame GOP and 68 ms to the last frame of the real proxies' ten-second GOPs (155 ms on one thread: frame threading made the difference), step back 2 ms, 11.3 % of a core at 25 fps with sound and the overlay (31.8 % at 59.94 fps, 27 % of it the picture alone), 1.4 % paused. Noted for later, not findings: the overlay's text block is still set for every frame drawn (8.8 % of samples), and 59.94 fps costs 27 % with nothing but the picture.
- **24 December 2026. Magvault adjusts its proxies for seeking** (owner): M4's test found the real proxies keep a keyframe every ten seconds (x264's default; Phase 8's one-second keyframe is not built yet), so a seek inside a GOP decodes up to 250 frames. The owner has Magvault adjust the proxies; MagPlay's side of that contract is `docs/proxy-spec.md` (M5.6): the rules a proxy meets, each with its reason, the ffmpeg lines in Magvault's profiles' terms, and `tests/proxy-check.py` to check a file. Beyond Phase 8's plan it asks for closed GOPs in HEVC, a constant frame rate said outright, square pixels, and the start timecode carried on purpose. The decoder's frame threading (`96140e8`) stays: it helps on any GOP and costs nothing on a short one. **Magvault answered and decided the same day (its D58):** every encode follows the sheet, with three corrections taken into it (the width from the display aspect, the range tag always `tv`, the audio split by channel number), a gap in the source filled by repeating the frame before, a keyframe every second in HQ too, and the checker in Magvault's tests with a `--source` check of the displayed shape; built now, every proxy encoded again. For MagPlay: nothing in the code; a clip with a dropout has a few more frames than the camera counted, which `opened` reports as it is.
- **24 December 2026. The decoder keeps its threads** (owner, after the performance tune run, `docs/tests/2026-12-perf-tune-stick.md`): on D58's one-second GOP one decode thread would meet the seek target (30 to 44 ms) and save 0.7 to 1.5 points of a core at 1×, but **the default stays frame threading with one thread a core**, not 1 or 2: the owner wants the threads. `MAGPLAY_DECODE_THREADS` stays for measurements. This replaces point (2) of the tune run's outcome above; the code followed on 26 December 2026.
- **24 December 2026. A size the host asks for is the window's own** (cloud session; M4's finding 1): `window` `size`, granted, is remembered whenever it comes, inside the first two seconds too; the two-second rule stays for sizes the compositor gives on its own (sway resizes a tiled window just after its first draw, so the first draw cannot tell), which a person's resize never falls within.
- **26 December 2026. The proxies' codecs stay, and MagPlay keeps FFmpeg** (owner, in the project chat): H.264 is as mature as it gets, light on resources, and its patents are about to expire, so the 320p proxies stay H.264 and `docs/proxy-spec.md` does not change (HQ proxies stay HEVC, as V1 says). FFmpeg is not a licence problem: MagPlay's code is Apache-2.0 and the released program is under the GPL, as decided on 19 December (GPL version 3 or later, linked against Ubuntu's FFmpeg). AV1, and a MagPlay without FFmpeg, are parked until after alpha.
- **26 December 2026. The codec of an HQ proxy is a choice** (owner, in the project chat): H.264 or HEVC, chosen where it is made, not a fixed rule, since HQ proxies are for certain projects and not a regular thing. This replaces "HQ proxies stay HEVC" in the entry above. For MagPlay: it plays both; `docs/proxy-spec.md` V1 and `tests/proxy-check.py` take both. Offering the choice is Magvault's.
- **27 December 2026. One Magvault window for alpha** (owner; Magvault's issue 36, option A): Magvault's package brings one fixed sway layout, the terminal left and MagPlay right. A computer that only dumps and logs starts straight into it; on an Ubuntu desktop it opens as one window. A proper GUI comes later, once the suite works. The second way is untried on a real screen: the next stick test checks it (`docs/prompts/reverse-threads-stick-check.md` §4). Nothing changes in MagPlay's code.
- **27 December 2026. A playing clip pauses when its window is hidden** (owner, in the project chat): minimised or on another workspace, after two seconds, and it stays paused when the window is seen again. Known and accepted: it cannot be listened to from another workspace. On the Ubuntu desktop a window wholly covered by another one pauses too (measured on a desktop computer the same day).
