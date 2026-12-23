# M3 on the stick: seek, step, shuttle, timecode, the overlay, loop, and the targets

For the Claude Code session on the roaming stick. Written 24 December 2026 by the cloud session, which wrote and pushed the code. Read `CLAUDE.md`, `docs/testing-guidelines.md` §10 and `docs/build-plan.md` (M3) first; `docs/tests/2026-12-m2-stick.md` is the last report and the shape to follow. `docs/host-guide.md` says what each command does now, with the transcript that checks it.

## What is built, and how far it was checked

| Step | Checked in the cloud (software drivers, no sound device) |
|---|---|
| M3.1 seek by `frame` and `seconds`; the decoder opened at a keyframe | headless at every GOP and rate; sound restarted from the seek |
| M3.2 the frame cache (72 MiB, furthest from the picture out first) | headless: a step back inside the cache decodes nothing |
| M3.3 `step`; `←` `→`, `Shift+←` `Shift+→`, `k` held with `j` / `l` | headless across GOP edges; clamped at both ends |
| M3.4 `rate` 2, 4, 8; `l`, `k`; frames skipped above 1×, no sound there | headless with a manual clock |
| M3.5 timecode: the tag, else `start_tc`, else none; drop-frame; `tc` in `position`; `seek` by `tc` | unit tests at every boundary; the fixtures with and without a tag |
| M3.6 the overlay: timecode, frame and count, time, speed, title, meters; `Shift+O`; `overlay` | drawn on software sway: the five lines readable at 640×360 and full screen; at 160×90 the block covers most of the picture (see §1.6) |
| M3.7 `loop` | headless: the frame after the last is frame 0, no gap in the clock |
| M3.8 the targets (PLAN §2) | **not measured: that is this test** |

## Before you start

- Pull `main`. No commits to `main` while this test is open (testing guidelines §10).
- `tests/run.sh full` must pass on the stick, and `DRAWING=gpu tests/view/sway.sh` (it now checks the overlay's corner too).
- `fonts-dejavu-core` is installed (`/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf`); without it the overlay has no text and the log says so.

## 1. By eye and ear, in sway

Start MagPlay from a terminal in sway (release build, `--debug`) and type the lines. Record every line to and from it, as last time.

1. **Seek.** `open` `25-g250.mp4` (300 frames, keyframes at 0 and 250), then `seek` `frame` 200, 7, 299, `seconds` 3.5: the burnt-in number is the frame asked, every time, paused. Then playing (`play` first): the picture and sound go on from the frame sought, no sound from before. Note the time from the `seek` line to the frame on screen (`frame N on screen` in the log, with `--debug`): the target is under 100 ms.
2. **Step.** With `k` held, `l` and `j` one frame each way; `←` `→`; `Shift+←` `Shift+→` one second (25 frames here; 30 on `2997-g30`). Across a GOP edge (`25-g250` has 300 frames with keyframes at 0 and 250: frame 250 → 249 decodes from frame 0 when the cache has not got it) and at both ends (frame 0 back stays 0; the last frame forward stays). A step back inside the cache: the frame is there at once (target under 20 ms, `frame N on screen` again).
3. **Shuttle.** `l` four times: 1×, 2×, 4×, 8×, the overlay's speed line following, the picture keeping up (the burnt-in numbers rise at the rate, nothing shown late), silent above 1×; `k` pauses. Back to 1× (`rate` 1): sound again from the picture.
4. **Timecode.** `25-g25.mp4` opens at `10:00:00:00` (its tag); `2997-g30.mp4` at `00:08:58;00` and at frame 60 shows `00:09:00;02` (00 and 01 dropped); `colour-bt709.mp4` has none, and with `"start_tc":"01:00:00:00"` shows `01:00:00:05` at frame 5. `seek` `"tc":"00:09:00;02"` on `2997-g30` lands on frame 60.
5. **The overlay.** Tiled and full screen, with `25-g25.mp4` opened with `"title":"Kgalagadi – Ñandú Été"`: five lines, white on a dark block, the accented letters right, the meters at the right edge. `Shift+O` hides it all (meters included) and shows it again; `overlay` `on` false the same. Screenshots (`grim`): tiled, full screen, and the smallest window (floating, 160×90).
6. **The smallest window.** At 160×90 the text is 9 px and the block covers most of the picture. **Owner's call** (PLAN §10): keep it, drop to fewer lines below some height (say timecode and speed only under 180 px), or make the text smaller still. Say in the report what you saw; the cloud session builds what the owner decides.
7. **Loop.** `loop` `on` true, `play` `sync.mp4`: at the end it goes round to frame 0 with no pause, the beep lands with the flash on every round (listen across three rounds), the overlay's frame count goes from the last frame (1829) to 0. Then `loop` off: the next round ends with `state` `ended`.
8. **A real proxy** (Q18): if one is on the stick, seek, step and shuttle through it, and say whether its timecode tag shows.

## 2. The targets (M3.8)

Release build (`target/release/magplay`), on the stick's host with its real GPU, Vulkan first, then `WGPU_BACKEND=gl`. Measure each three times and give the median:

| What | Target | How |
|---|---|---|
| Opening a 320p proxy to the first frame | under 300 ms | `open` line sent → `frame N on screen` in the log (`--debug`; the log's times are to the millisecond) |
| Seek to any frame | under 100 ms | the same, from the `seek` line; the worst of five frames on `25-g250.mp4` |
| Step back inside the cache | under 20 ms | the same, `step` −1 after playing a few seconds |
| CPU while playing at 1× with sound | under 15 % of one core | `top -p $(pidof magplay)` over 30 s of `25-g25.mp4`; then `5994-g60.mp4`; then with the overlay hidden |

M1 found Vulkan 8 to 14 % and GL 12 % at 25 fps, 24 % at 59.94; M2 found 21 to 24 % with sound (part of it the resume-from-zero since fixed). Suspects, in the order to try if the target is missed: the overlay set again every frame (compare with it hidden); the sound thread's 2 ms wake-ups (`FILL_EVERY` in `sound/engine.rs`); resampling when the device's rate is the clip's; GL's texture uploads. Report the numbers; the cloud session fixes what misses, with the numbers in `docs/build-plan.md` M3.8.

## 3. Report

`docs/tests/2026-12-m3-stick.md` as last time: host, GPU and driver, sway version, what passed, what failed with the commit, the numbers of §2, the screenshots under `docs/tests/assets/2026-12-m3-stick/`, and what the owner decided in §1.6. If everything passed and the targets are met, mark M3.8 ✓ and M3 done in `docs/build-plan.md` in the same commit, and tell the owner. The cloud session fixes what failed.
