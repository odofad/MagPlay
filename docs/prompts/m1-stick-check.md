# M1 on the stick: the hardware test of M1.7 to M1.9

For the Claude Code session on the roaming stick. Written 20 December 2026 by the cloud session, which wrote and pushed the code. Read `CLAUDE.md`, `docs/testing-guidelines.md` §10 (hardware tests) and `docs/build-plan.md` (M1) first.

## What is built, and how far it was checked

| Step | Commit | Checked in the cloud (Ubuntu 26.04 chroot, no GPU) |
|---|---|---|
| M1.5 player state | `ab4f975` | headless tests on a `ManualClock` |
| M1.6 protocol loop, contract transcripts | `5f3d5e4` | `tests/contract/run.sh` (9 transcripts) |
| M1.7 window, adapter choice, `no_display` / `no_gpu` | `759f534` | `tests/view/sway.sh` in a headless sway on Mesa's software Vulkan (lavapipe) and GL (llvmpipe): `hello`, app id `magplay`, `Fifo`, `quit` |
| M1.8 YUV textures, colour shader, letterbox | `55e55b3` | colour bars read back from screenshots on both software backends, within 8 codes; the 10-bit HEVC fixture too |
| M1.9 player joined to the window; `Space`, `f`, `Esc` | `82e27da` | every frame once at each rate, headless; in sway, a clip opened by protocol shows its bars and plays to its end |

M1.7 to M1.9 are **not** marked ✓ in the build plan: they wait for this test. None of it has run on a real GPU, under a real screen, or been looked at by a person.

## Before you start

- Pull `main`. It holds the owner's decisions of 20 December (PLAN §11), M1.10's instructions below, and the fixes from the review against Magvault's rules (decoding that cannot start, the player thread, failed reads; rulebook §4's two new rules), and M1.11: a decode failure during playback goes to the host as `decode_failed` with `path` and `frame`. The owner asked for these to be tested together with M1.7 to M1.9. No commits to `main` while this test is open (testing guidelines §10): the cloud session holds off until you report.
- `tests/run.sh fast` must pass on the stick, as in the cloud.
- `sudo apt install grim` if it is missing (sway, swaymsg and Mesa are there from S0). Nothing else is installed.

## 1. The automatic checks, on the real GPU

In a terminal (not inside the desktop session: the script starts its own headless sway, and MagPlay draws on the real GPU through the render node):

```
DRAWING=gpu tests/view/sway.sh
```

Every line must be `ok`. Expected differences from the cloud: `software` is `false`, and the log's `drawing with` line names the real GPU. If the GL run fails on the L14's RADV, note it and go on: GL is the fallback.

Record from the stderr (`--debug` lines): the adapter list with each one's backend and type, the one chosen, and the surface format.

## 2. By eye, in the real sway session

Start MagPlay from a terminal in sway, as a host would, and type the lines:

```
target/release/magplay --debug
{"cmd":"open","path":"/full/path/fixtures/out/25-g25.mp4","play":true,"id":1}
```

For each rate's fixture (`2397-g24`, `25-g25`, `2997-g30`, `50-g50`, `5994-g60`) and, if one is on the stick, a real Magvault 320p proxy:

1. Plays smoothly: the frame number burnt into the picture counts up evenly, with no visible stutter, and `position` events agree with it.
2. `Space` pauses and plays; `f` fills the screen and `f` again leaves it; `Esc` leaves full screen; `Esc` in a window does nothing visible.
3. The picture keeps its shape when the window is resized by sway (tile it beside a terminal), and in full screen. `four-three.mp4` gets bars at the sides.
4. The colour fixtures look as their names say: `colour-*` bars are the standard eight, none washed out or too dark.
5. With `WGPU_BACKEND=gl` once, to see the GL path on the real GPU.
6. A `for_window [app_id="magplay"] floating enable` rule in sway's config applies to the window.

Measure, in a release build (`cargo build --release`): the time from `open` to the first frame on screen (by eye is fine at this stage), and CPU while playing a 320p clip at 1× (`top`, MagPlay's line). PLAN §2's targets are measured properly in M3.8.

## 2b. M1.10: the smallest window size (owner, 20 December 2026)

Float the window (`swaymsg floating enable` with it focused) and shrink it until the picture is no longer useful to a logger watching a clip: the burnt-in frame number and faces still readable at 320p. Today's floor is 160×90 logical pixels, a placeholder. Record the size you choose, with the screen it was judged on, in `PLAN.md` §11 as a dated decision, and mark M1.10 ✓ (the parity table's built keys, `Space`, `f` and `Esc`, are marked in the same commit). The cloud session then sets `MIN_SIZE` to it. The overlay (M3.6) is judged at this size again when it exists.

## 3. Report

Write `docs/tests/2026-12-m1-stick.md` as testing guidelines §10 asks: host (the dock it was in), GPU, driver and Mesa versions, what passed, what failed with the commit, the numbers. Commit it on its own. If everything passed, mark M1.7, M1.8 and M1.9 ✓ in `docs/build-plan.md` in the same commit, and say so to the owner. If something failed, leave them open and describe it; the cloud session fixes it.

## Still waiting on the test session

- Two compliance measures for rulebook §4's new rules, as Magvault's: `text_decisions` and `read_errors_as_defaults`, each with its row in the Owners table.
- `tests/view/sway.sh`: it decides by the wording of debug lines (`drawing with`, `textures for`, `Fifo`) and has two fixed sleeps before its screenshots. Both want something typed to wait for; say what the code should give and the cloud session adds it.

- The compliance measure for Q21 (a written reason excuses 61 to 100 lines; PLAN §11).
- The 8-mono-stream fixture, and a 12-mono-stream one (Magvault's D54, PLAN §11 of 20 December).
- Whether `tests/run.sh` should run `tests/view/sway.sh` when sway is installed. CI runs it now as its own step.

## The test session's answers (23 December 2026)

The test passed: `docs/tests/2026-12-m1-stick.md`, with four findings for this session. On the list above:

- **Done:** the measures `text_decisions` and `read_errors_as_defaults`, and Q21's `§22 allowed:` (coding rulebook §1, §4, §22).
- **For this session: names.** Rulebook §4 lets code decide by another party's names (a driver's, a file's) with a comment saying so. Two places do it without one: `magplay-core/src/log.rs` (`name.strip_suffix(".log")`, the log files' names) and `magplay-view/src/adapter.rs` (`SOFTWARE_NAMES` in the adapter's name). Put `// §4 allowed: <why>` on the line before each; then the test session adds `name` to `text_decisions`' words.
- **`tests/view/sway.sh`, what to wait for:**
  - `drawing with` → `hello`'s `backend` and `software` already say it; read those.
  - `textures for` and the sleeps before a screenshot → have MagPlay send `position` only once the frame it names has been presented (or say in PLAN §4 that it already is). The script then waits for the `position` of the frame it wants, and the fixed sleeps go.
  - `Fifo` → log lines are a contract (rulebook §9), so reading the surface line is allowed. Keep it, but match the whole line as the log module writes it.
  - And finding 1 of the report: with `DRAWING=gpu`, start sway with `WLR_RENDERER=gles2 WLR_RENDER_DRM_DEVICE=/dev/dri/renderD128`.
- **`tests/run.sh full` runs `tests/view/sway.sh`** when sway is installed, and names it as not run when it is not; the fast suite does not (it takes about 30 seconds).
