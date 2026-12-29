# Prompt: spike S0 on the roaming stick

For a Claude Code session on the roaming stick, in a clone of this repo. Written 19 December 2026. The roaming stick is a USB stick with Ubuntu Server 26.04 that is docked into different machines; it replaced test machine A and test machine B as the pre-alpha machine (`PLAN.md` §11). It is docked first into an old ThinkPad.

## The task

Do the spike S0 in `docs/build-plan.md`, steps S0.1 to S0.6, on the roaming stick: Ubuntu Server 26.04 (no desktop), on whichever host it is docked into. Read `PLAN.md`, `CLAUDE.md` and everything in `docs/` first.

## Part 1: look before installing

Report to the owner, before changing anything:

- **the host**: its make and model (`cat /sys/class/dmi/id/sys_vendor /sys/class/dmi/id/product_version`), the CPU model, the memory;
- `lspci -k` for the graphics and sound devices and the drivers bound to them; if there is an NVIDIA card, whether `nouveau` or NVIDIA's own driver is bound;
- the sound devices (`aplay -l`, if present);
- the screen (a laptop's own panel, or an external one) and which GPU drives it;
- free space on the stick, and that the installed Python works (`python3 -c 'print("ok")'`).

Then propose the install, as one list with a reason per package, from Ubuntu's archive only (no rustup, no other sources), and **wait for the owner's yes**:

- build: `rustc`, `cargo`, `rustfmt`, `rust-clippy`, `libavcodec-dev`, `libavformat-dev`, `libavutil-dev`, `libswresample-dev`, `libvulkan-dev`, `pkg-config`, `clang`, `git`, `ffmpeg`;
- a Wayland session: `sway`, `foot` (a terminal for sway), `fonts-dejavu-core`, `grim` (screenshots);
- graphics: `mesa-vulkan-drivers` (Vulkan for Intel, AMD and NVIDIA's NVK, so the stick works when docked elsewhere), `libegl-mesa0`, `vulkan-tools`, `mesa-utils`. **No NVIDIA driver** unless the owner asks;
- sound: `pipewire`, `pipewire-alsa`, `pipewire-pulse`, `wireplumber`.

## Part 2: start sway, then work inside it

The stick has no desktop. After the installs:

1. The owner logs in **on the host's own screen and keyboard** (a text console, not SSH) and starts sway: `sway`.
2. In sway, the owner opens a terminal (`Super+Enter` opens `foot`), goes to the repo and starts Claude Code there, then says: *Continue docs/prompts/s0-spike-roaming.md from part 2.*
3. From then on the session has `WAYLAND_DISPLAY` and the user's PipeWire, so windows and sound work. Check both before S0.3: `echo $WAYLAND_DISPLAY` and `wpctl status`.

S0.1 and S0.2 need no screen: they may be done before sway, from any shell, once the build packages are in.

## Rules for this run

- **Ubuntu's own Rust (1.93).** Set `rust-version = "1.93"`. If a crate needs newer Rust, pick an older version of it; if none works, stop and report.
- **Branch `spike/s0`.** Its code is throwaway and never merged. Push it only if the owner asks.
- **Test clips** are made with `ffmpeg`'s test sources into a scratch folder outside the repo. Never commit media.
- **S0.1:** versions of `ffmpeg-next`, `wgpu`, `winit`, `cpal`, `serde`, `serde_json` that build together against FFmpeg 8.0. `winit` with Wayland only (no X11 feature); `wgpu` with Vulkan and GL only. Then `cargo vendor` and a build with `--offline`.
- **S0.2:** decode a 320p H.264 clip, an 8-bit HEVC clip and a 10-bit HEVC clip; print PTS, time base and colour tags for the first frames.
- **S0.3:** in sway. Record what Vulkan and GL report (`vulkaninfo --summary`, `eglinfo` or `glxinfo -B` if present) and which GPU `wgpu` picks. Show a YUV frame on Vulkan, then forced to GL. An old laptop's GPU may have no Vulkan, or only partial Vulkan: then GL is the result that counts, and say so.
- **S0.4:** native Wayland only, never X11 or XWayland; app id `magplay`. Check: size set, full screen, and a rule in a scratch sway config, `for_window [app_id="magplay"] move right`, putting the window right of a `foot` terminal. With `WAYLAND_DISPLAY` unset the program fails with an error, not an X11 window. Do not change the owner's own sway config; load the rule with `swaymsg` for the test.
- **S0.5:** 8 channels, one tone each, through PipeWire to the default device. Record the device, rate, period and latency. A laptop's own speakers are fine; if none play, say so: the numbers still count.
- **S0.6:** `ab_glyph` with DejaVu Sans Mono from `fonts-dejavu-core`, read from its installed path. Draw a timecode (`10:04:12;05`) and a title with accented letters (`Kgalagadi – Ñandú Été`).
- **Screenshots** with `grim`, kept out of the repo unless needed for the record.
- **Leave the stick and its host as found**, apart from the approved packages: close every window you open; delete scratch files outside the repo.

## When done

1. On `main`, one docs commit (follow `docs/commit-rulebook.md`) that:
   - adds a dated entry to `PLAN.md` §11 with: the crate versions chosen and their features; what worked and what did not; the host (make, model, CPU), its GPUs, the driver and Mesa versions, the GPU `wgpu` picked; sway's version; the sound device, rate, period and latency; the text choice for the overlay; anything that changes the build plan;
   - marks S0.1 to S0.6 done (✓) in `docs/build-plan.md`;
   - adds any new crate (for example `ab_glyph`) to the table in `docs/coding-rulebook.md` §11;
2. **Show the owner the commit before pushing it.** Push only on their yes.
3. Delete the `spike/s0` branch locally.
4. Report: a short summary of the findings and anything the owner must decide.
