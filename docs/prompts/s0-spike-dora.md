# Prompt: spike S0 on dora's host

For a Claude Code session started on dora's host, from a terminal inside the GNOME desktop, in a clone of this repo. Written 19 December 2026.

## The task

Do the spike S0 in `docs/build-plan.md`, steps S0.1 to S0.6, on this machine: dora's host, stock Ubuntu 26.04 GNOME on Wayland, AMD Ryzen 3 2200G with Radeon Vega graphics (Mesa RADV), 16 GB. Read `PLAN.md`, `CLAUDE.md` and everything in `docs/` first.

## Rules for this run

- **This is Goofy's console PC.** Ask the owner before installing any package, listing exactly what and why. Expected, from Ubuntu's archive only (no rustup, no other sources): `rustc`, `cargo`, `rustfmt`, `rust-clippy`, `libavcodec-dev`, `libavformat-dev`, `libavutil-dev`, `libswresample-dev`, `libvulkan-dev`, `pkg-config`, `clang`, and for checks `vulkan-tools`, `mesa-utils`. Leave the desktop as you found it: close every window you open; delete scratch files outside the repo.
- **Ubuntu's own Rust (1.93).** Set `rust-version = "1.93"`. If a crate needs newer Rust, pick an older version of it; if none works, stop and report.
- **Branch `spike/s0`.** Its code is throwaway and is never merged. Push it only if the owner asks.
- **Test clips** are made with `ffmpeg`'s test sources into a scratch folder outside the repo. Never commit media.
- **S0.1:** pick versions of `ffmpeg-next`, `wgpu`, `winit`, `cpal`, `serde`, `serde_json` that build together against FFmpeg 8.0. `winit` with Wayland only (no X11 feature); `wgpu` with Vulkan and GL only. Then `cargo vendor` and a build with `--offline`.
- **S0.2:** decode a 320p H.264 clip, an 8-bit HEVC clip and a 10-bit HEVC clip; print PTS, time base and colour tags for the first frames.
- **S0.3:** real GPU here. Record what Mesa reports (`vulkaninfo --summary`, `glxinfo -B`). Show a YUV frame on Vulkan, then forced to GL. The VM part of S0.3 is **not** done in this run: say so in the results.
- **S0.4:** native Wayland only, never X11 or XWayland; app id `magplay`. Check: size set, full screen, and that with `WAYLAND_DISPLAY` unset the program fails with an error rather than opening an X11 window.
- **S0.5:** 8 channels, one tone each, through PipeWire (`pipewire-alsa`) to the default device. Record the device rate, period and latency.
- **S0.6:** `ab_glyph` with DejaVu Sans Mono from `fonts-dejavu-core`, read from its installed path. Draw a timecode (`10:04:12;05`) and a title with accented letters (`Kgalagadi – Ñandú Été`).
- **Screenshots:** if any are useful, take them with GNOME's screenshot tool and keep them out of the repo unless they are needed for the record.

## When done

1. On `main`, one docs commit (follow `docs/commit-rulebook.md`) that:
   - adds a dated entry to `PLAN.md` §11 with: the crate versions chosen and their features; what worked and what did not; the GPU, driver and Mesa versions; the audio device, rate, period and latency; the text choice for the overlay; anything that changes the build plan;
   - marks S0.1 to S0.6 done (✓) in `docs/build-plan.md`, noting that the VM half of S0.3 is still to do;
   - adds any new crate (for example `ab_glyph`) to the table in `docs/coding-rulebook.md` §11.
2. **Show the owner the commit before pushing it.** Push only on their yes.
3. Delete the `spike/s0` branch locally.
4. Report: a short summary of the findings and anything the owner must decide.
