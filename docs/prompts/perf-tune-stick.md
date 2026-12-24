# The performance tune run on the stick: where the CPU goes, and what each change buys

For the Claude Code session on the roaming stick. Written 24 December 2026 by the cloud session at the owner's ask, after M4's second round met every target (`docs/tests/2026-12-m4-stick.md`). This run is not a pass/fail test: it measures where MagPlay's time goes on real hardware, tries the changes that could cut it, and reports the numbers so the owner can decide what stays. Read `CLAUDE.md` and `docs/testing-guidelines.md` §10 first; testing guidelines §10's "no commits to `main` during an open test" holds for the cloud session, so say when the run starts and ends.

Pull `main`; `tests/run.sh full` and `DRAWING=gpu tests/view/sway.sh` must pass. Release build (`cargo build --release --locked --offline`). Same machine and screen as the M4 rounds; say the commit.

**What the cloud session already knows** (this workspace has no GPU, so only the headless parts are measurable here): headless at 1× for 10 s, the decoder, the player loop and the clip's sound mixing together cost **2.9 % of a core at 25 fps and 5.9 % at 59.94 fps** on one decode thread (`MAGPLAY_DECODE_THREADS=1`), and about 20 % more than that with frame threading on (0.59 s against 0.48 s of CPU in 10 s). So of the stick's 9.4 % at 25 fps with the overlay hidden, and 27 % at 59.94 fps, **most is the window's thread**: about 2 ms of CPU a frame for presenting a 568×320 picture, which is a lot. The second round's `perf` could not say where in that thread, because the summary listed symbols, not libraries, and the window's work is in wgpu, Mesa and the kernel. Since the second round: the overlay's block is one byte a pixel with the colour in the shader (`d634ea7`), so the `Typesetter::block` share should drop again.

## 1. Proxies

Use the new proxies made to `docs/proxy-spec.md` (Magvault's D58) if Courage has put them on the stick: `tests/proxy-check.py` on each must say `ok` on every rule (paste one output into the report). If they are not there, say so and use the old ones for everything but §4; the fixtures (`fixtures/out/`) serve for the rest either way.

## 2. Where the window's thread spends its time

The main measurement. `5994-g60.mp4` looping at 1× in a 640×360 floating window, Vulkan, 20 s, **overlay hidden** (`overlay` `on` false), no `--debug`:

```
perf record -g --call-graph dwarf -F 999 -p <pid> -- sleep 20
perf report --no-children --sort comm,dso --stdio | head -60        # by thread and library
perf report --no-children --sort comm,sym --stdio --comm magplay | head -80   # the main thread's symbols
perf report --children --sort sym --stdio --comm magplay | grep -E "wgpu|winit|anv|mesa|vulkan|magplay_view|ioctl|poll|memcpy" | head -40
```

(`--comm magplay` is the main thread; the others are named `player`, `decode`, `sound`, `host-lines`, `av:h264:*`. If `dwarf` is too slow or the binary lacks frame pointers, `--call-graph fp` with `RUSTFLAGS="-C force-frame-pointers=yes"` on a rebuild is fine; say which.) Then the same with the overlay **shown**, so its share after `d634ea7` is known.

What to look for, and say in the report with its share of the main thread's samples:
- `wgpu_core::device::queue::...write_texture` and anything under it (`StagingBuffer`, `vkAllocateMemory`, `memcpy`): the three planes uploaded a frame. If this is a large share, the cloud session can keep a staging buffer instead of wgpu allocating one per upload.
- `get_current_texture` / `vkAcquireNextImageKHR` / `vkQueuePresentKHR` and the kernel under them (`ioctl`, `poll`, `drm_*`): the swapchain. A large share here is the driver's wait for the display, and may be a spin: say whether the samples are in user or kernel space.
- `winit` / `calloop` / `wayland` symbols: the event loop's wakeups.
- `magplay_view::meters`, `overlay`, `picture`: ours.
- `malloc`/`free` under any of them.

## 3. The same, GL

`WGPU_BACKEND=gl`, overlay hidden, the by-library report only. GL was within two points of Vulkan in the second round; the question is whether the time is in the same places.

## 4. Frame threading: what it costs at 1×, what it buys on a one-second GOP

On a D58 proxy (keyframe every second) if there is one, else `25-g25.mp4` and `5994-g60.mp4`:

| | `MAGPLAY_DECODE_THREADS=1` | `=2` | unset (one a core) |
|---|---|---|---|
| CPU at 1×, 25 fps, overlay hidden, 30 s | | | |
| CPU at 1×, 59.94 fps, overlay hidden | | | |
| Seek, worst of five (249, 120, 299, 10, 200 on a 25 fps clip; the proxy's own frames on the D58 proxy), medians of three | | | |
| Reverse at −2× for 10 s: frames shown a second (count `position` lines, or the log's `frame N on screen` with `--debug`) | | | |

If the one-second GOP makes the seek target hold on one thread, and threads cost CPU at 1×, the owner may want the default at 1 or 2 rather than one a core; the numbers decide, not the prompt.

## 5. Small things, each its own number

Each at 25 fps and 59.94 fps, 30 s, CPU of the process, against the §4 "unset" column as the baseline:
1. `--debug` on (the `frame N on screen` lines and the rest) against off: the log's cost.
2. The window at 160×90, 640×360, 1280×720, full screen: the draw's cost by size.
3. `overlay` hidden against shown, now that the block is one byte a pixel.
4. Paused, overlay shown, for 30 s: still 1.4 %?

## 6. Report

Append `docs/tests/2026-12-perf-tune-stick.md` with every table and the perf excerpts (the raw `perf report` outputs go in `docs/tests/assets/2026-12-perf-tune-stick/`), what you read in them, and nothing fixed on the stick: the changes are the cloud session's, from the numbers. Say at the end which three things cost the most, in order.
