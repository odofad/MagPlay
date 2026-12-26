# A short round on the stick: reverse without holds, and the decoder's threads

For the Claude Code session on the roaming stick. Written 26 December 2026 from claude_vm, after the tune run (`MagPlay/docs/tests/2026-12-perf-tune-stick.md` in `odofad/test-evidence`). Two changes came after that run and have only been tested without a screen:

- **Reverse** (`023520e`): the group of pictures before is decoded ahead while the cache serves, so a steady reverse should no longer wait at every group's edge.
- **The decoder's threads:** one a core, as the owner decided (PLAN §11, "The decoder keeps its threads"). This is what the tune run measured as "unset", so its numbers should come back.

Read `CLAUDE.md` and `docs/testing-guidelines.md` §10 first. Pull `dev2` and record the commit. `tests/run.sh full` and `DRAWING=gpu tests/view/sway.sh` must pass. Release build, and its sha256. The same machine and screen as the tune run if it is there; name the machine either way. No code changes on the stick, and nothing installed without the owner's yes.

`MAGPLAY_DECODE_THREADS` is unset unless a step says otherwise. "The proxy" is `~/d58_proxies/d58_320p_25fps_q49.mp4`.

## 1. Reverse at −2×

As the tune run's §4 measured it: `--debug`, the proxy, `seek` to frame 9000, `rate` −2 for 10 s; holds are gaps of 150 ms or more in the picture, from the log's `frame N on screen` lines.

| | last time | expected | now, Vulkan | now, GL |
|---|---|---|---|---|
| Pace | 2.00× | 2.00× | | |
| Holds of 150 ms or more in 10 s | 7 (150 to 169 ms) | 0 | | |

1. The log says `frame N on screen` about eight times a second, not for every frame, so its ordinary spacing is near 125 ms. Give the median and the longest gap as well as the count, so a hold is told apart from the log's own pace.
2. The first group after the seek may wait once, before there is anything decoded ahead: say so if it does, and count it apart.
3. The same at −1× for 10 s, and at −2× on `~/d58_proxies/d58_320p_50fps_FS7_A019C001.mp4` from its last frame.
4. The owner watches −2× on the proxy: is it steady, or does it still catch once a second?

## 2. Seeks

Medians of three, Vulkan, overlay hidden, the tune run's frames:

| | last time, unset | target | now |
|---|---|---|---|
| The proxy, worst of 249, 120, 299, 10, 200 | 32 ms | under 100 ms | |
| The proxy, worst of 24, 1249, 5024, 7774, 10149 | 33 ms | under 100 ms | |
| `25-g250.mp4`, worst of 249, 120, 299, 10, 200 | 53 ms | under 100 ms | |

## 3. CPU at 1× with sound

30 s each, 640×360 floating, Vulkan, no `--debug`, as before:

| | last time, unset | now |
|---|---|---|
| The proxy, overlay hidden | 15.8 % | |
| The proxy, overlay shown | 16.2 % | |
| `5994-g60.mp4`, overlay hidden | 27.2 % | |
| Paused, overlay shown | 1.5 % | |

PLAN §2's target is under 15 % of a core. The proxy was just over it with threads (15.1 % on one thread). Report the number as it is; whether that is acceptable is the owner's to say.

## 4. Report

`MagPlay/docs/tests/2026-12-reverse-threads-stick.md` in `odofad/test-evidence`: the machine, the commit, the sha256, the tables, what the owner saw. Screenshots and logs go beside it. A failed step is a Forgejo issue labelled `bot` and `test-failure`. Tell the owner when it is done.
