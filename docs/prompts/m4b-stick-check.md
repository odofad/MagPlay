# M4, second round on the stick: the state file, seeks with threads, the CPU again

For the Claude Code session on the roaming stick. Written 24 December 2026 by the cloud session after `docs/tests/2026-12-m4-stick.md`; a short round, the rest of M4 passed. Read `CLAUDE.md` and `docs/testing-guidelines.md` §10 first.

Pull `main`; `tests/run.sh full` and `DRAWING=gpu tests/view/sway.sh` must pass. Release build.

## 1. The state file (finding 1, `0df0c6c`)

1. Opened floating (the `for_window` rule), `window` `"size":"800x450"` at once, quit: `state file written` in the log and `size: 800x450`; the next floating start opens at 800×450.
2. Opened floating, wait three seconds, sway's `resize set 700 400`, quit: `size: 700x400`.
3. Opened tiled, quit: no file, `the window's size is the compositor's` (as before).
4. The owner's drag, as before, still remembered.

## 2. Seeks with frame threading (`96140e8`)

Worst of five on `25-g250.mp4` (249, 120, 299, 10, 200) and on the proxy to the last frame of a GOP (249, 499, 749, 999), medians of three, from the log's times:

| | default (one thread a core) | `MAGPLAY_DECODE_THREADS=1` |
|---|---|---|
| `25-g250.mp4` | | 126 ms last time |
| the proxy | | 130 to 185 ms last time |

And whether playback at 1× is as before with threads (no frame late, `position` steady), and the CPU at 1× with sound is not higher than §3's.

## 3. The CPU again (`7f71073`)

As before, medians of three, Vulkan and GL: `25-g25.mp4` with the overlay (15.9 % last time, target 15 %) and hidden (9.4 %); `5994-g60.mp4` with the overlay (43.0 %) and hidden (27.2 %); paused (1.4 %). If `5994-g60.mp4` with the overlay is still more than a few points over hidden, `perf` again as last time.

## 4. Report

Append to `docs/tests/2026-12-m4-stick.md` as "Second round", with the numbers. If §1 passes and the CPU at 25 fps is under 15 %, mark M4.4 and M4 (but M4.7) done in `docs/build-plan.md` in the same commit; M3.8 too if the seek target is met on the proxy, or say what it is now and leave it to the owner. Tell the owner either way.
