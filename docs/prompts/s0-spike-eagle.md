# Prompt: spike S0 on eagle

For a Claude Code session on eagle, in a clone of this repo. Written 19 December 2026. eagle replaced dora (faulty memory) as the pre-alpha hardware machine (`PLAN.md` §11).

## The task

Do the spike S0 in `docs/build-plan.md`, steps S0.1 to S0.6, on eagle: Ubuntu Server 26.04 (no desktop), an Intel 10th-generation CPU, an NVIDIA T400 (Turing). Read `PLAN.md`, `CLAUDE.md` and everything in `docs/` first.

## Part 1: look before installing

Report to the owner, before changing anything:

- the CPU model (does it have Intel graphics, or is it an "F" model without?), `lspci -k` for the graphics and sound devices and the drivers bound to them;
- whether an NVIDIA driver is installed (`nvidia-smi`, `ubuntu-drivers list`), or the open `nouveau` driver is bound;
- the sound devices (`aplay -l`, if present): onboard, and HDMI or DisplayPort through the T400;
- whether a screen is connected, and to which GPU;
- free disk space, and the installed Python works (`python3 -c 'print("ok")'`).

Then propose the install, as one list with a reason per package, from Ubuntu's archive only (no rustup, no other sources), and **wait for the owner's yes**:

- build: `rustc`, `cargo`, `rustfmt`, `rust-clippy`, `libavcodec-dev`, `libavformat-dev`, `libavutil-dev`, `libswresample-dev`, `libvulkan-dev`, `pkg-config`, `clang`, `git`, `ffmpeg`;
- a Wayland session: `sway`, `foot` (a terminal for sway), `fonts-dejavu-core`, `grim` (screenshots);
- graphics: `mesa-vulkan-drivers`, `vulkan-tools`, `mesa-utils`; for the NVIDIA card, say what is installed now and what each choice needs (NVIDIA's own driver, which sway runs only with `--unsupported-gpu`; or Mesa's NVK). **The driver choice is the owner's** (`PLAN.md` §10): ask, do not choose;
- sound: `pipewire`, `pipewire-alsa`, `pipewire-pulse`, `wireplumber`.

## Part 2: start sway, then work inside it

eagle has no desktop. After the installs:

1. The owner logs in **on eagle's own screen and keyboard** (a text console, not SSH) and starts sway: `sway` (with NVIDIA's own driver: `sway --unsupported-gpu`).
2. In sway, the owner opens a terminal (`Super+Enter` opens `foot`), goes to the repo and starts Claude Code there, then says: *Continue docs/prompts/s0-spike-eagle.md from part 2.*
3. From then on the session has `WAYLAND_DISPLAY` and the user's PipeWire, so windows and sound work. Check both before S0.3: `echo $WAYLAND_DISPLAY` and `wpctl status`.

S0.1 and S0.2 need no screen: they may be done before sway, from any shell, once the build packages are in.

## Rules for this run

- **Ubuntu's own Rust (1.93).** Set `rust-version = "1.93"`. If a crate needs newer Rust, pick an older version of it; if none works, stop and report.
- **Branch `spike/s0`.** Its code is throwaway and never merged. Push it only if the owner asks.
- **Test clips** are made with `ffmpeg`'s test sources into a scratch folder outside the repo. Never commit media.
- **S0.1:** versions of `ffmpeg-next`, `wgpu`, `winit`, `cpal`, `serde`, `serde_json` that build together against FFmpeg 8.0. `winit` with Wayland only (no X11 feature); `wgpu` with Vulkan and GL only. Then `cargo vendor` and a build with `--offline`.
- **S0.2:** decode a 320p H.264 clip, an 8-bit HEVC clip and a 10-bit HEVC clip; print PTS, time base and colour tags for the first frames.
- **S0.3:** in sway. Record what Vulkan and GL report (`vulkaninfo --summary`, `eglinfo` or `glxinfo -B` if present) and which GPU `wgpu` picks. Show a YUV frame on Vulkan, then forced to GL. If the CPU has Intel graphics, try that adapter too.
- **S0.4:** native Wayland only, never X11 or XWayland; app id `magplay`. Check: size set, full screen, and a rule in a scratch sway config, `for_window [app_id="magplay"] move right`, putting the window right of a `foot` terminal. With `WAYLAND_DISPLAY` unset the program fails with an error, not an X11 window. Do not change the owner's own sway config; load the rule with `swaymsg` for the test.
- **S0.5:** 8 channels, one tone each, through PipeWire to the default device. Record the device, rate, period and latency. If no speaker is connected, say so: the numbers still count.
- **S0.6:** `ab_glyph` with DejaVu Sans Mono from `fonts-dejavu-core`, read from its installed path. Draw a timecode (`10:04:12;05`) and a title with accented letters (`Kgalagadi – Ñandú Été`).
- **Screenshots** with `grim`, kept out of the repo unless needed for the record.
- **Leave eagle as found**, apart from the approved packages: close every window you open; delete scratch files outside the repo.

## When done

1. On `main`, one docs commit (follow `docs/commit-rulebook.md`) that:
   - adds a dated entry to `PLAN.md` §11 with: the crate versions chosen and their features; what worked and what did not; the GPUs, the NVIDIA driver and Mesa versions, the GPU `wgpu` picked; sway's version; the sound device, rate, period and latency; the text choice for the overlay; anything that changes the build plan;
   - marks S0.1 to S0.6 done (✓) in `docs/build-plan.md`;
   - adds any new crate (for example `ab_glyph`) to the table in `docs/coding-rulebook.md` §11;
   - moves the NVIDIA driver point in `PLAN.md` §10 to §11 if the owner decided it.
2. **Show the owner the commit before pushing it.** Push only on their yes.
3. Delete the `spike/s0` branch locally.
4. Report: a short summary of the findings and anything the owner must decide.
