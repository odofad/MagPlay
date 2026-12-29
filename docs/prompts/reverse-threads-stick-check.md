# A round on the stick: reverse without holds, the decoder's threads, and one Magvault window

For the Claude Code session on the roaming stick. Written 26 December 2026 on the building machine, after the tune run (`MagPlay/docs/tests/2026-12-perf-tune-stick.md` in `odofad/test-evidence`). Three changes came after that run and have only been tested without a screen; another part, one Magvault window, was added on 27 December (§4):

- **Reverse** (`023520e`): the group of pictures before is decoded ahead while the cache serves, so a steady reverse should no longer wait at every group's edge.
- **The decoder's threads:** one a core, as the owner decided (PLAN §11, "The decoder keeps its threads"). This is what the tune run measured as "unset", so its numbers should come back.
- **Opening on the decode thread** (27 December): the player's loop used to wait about 20 ms for the file and its decoder at every seek and at every group backwards, a whole frame at 25 fps and −2×. It no longer waits, which should help reverse and seeks both.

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
3. The same at −1× for 10 s, and at −2× on the 50 fps, eight-channel proxy in `~/d58_proxies` from its last frame.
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

## 4. One Magvault window

The owner chose it on 27 December 2026 (`odofad/magvault` issue 36, option A): Magvault's package will bring one fixed layout, a terminal on the left and MagPlay on the right, so the person arranges nothing. A computer that only dumps and logs starts straight into it; on an Ubuntu desktop the Magvault icon opens the same layout as one window, which is sway running inside the desktop. The first way is how every test here has run. **The second way was tried on a desktop computer on 27 December 2026 and its picture held** (§4.3); this check adds the stick's hardware and the first way.

The trial layout is `docs/prompts/one-window.sway`. Use the release build and the same proxy. `LEFT` is the terminal's command (`foot`).

**Known from the building machine, with no screen and software drawing:** the layout lands right (left 1208, right 708 of 1916 pixels), the keyboard stays with the left program, and ending the left program ends the window. But while the clip played, screenshots of the outer desktop came out **black in about half the tries** (never paused, and never in one sway alone; Vulkan and GL alike; the inner sway's own screenshots were always right). It may be only the software drawing or the screenshot. On the desktop computer's graphics none of 10,129 frames was black. Look for it here too.

### 4.1 Straight into it

From the console, `LEFT=foot sway -c docs/prompts/one-window.sway`, at the screen's own size, then at 1366×768 (sway's `output … mode`, or `--custom` when the screen has no such mode). MagPlay started from the terminal, with the proxy.

1. The terminal is left, MagPlay right, with no hand on it. Give the terminal's columns and rows (`stty size`) and MagPlay's size at both screen sizes. Magvault wants 150 by 42, and 120 by 36 at the least: say where that is not reached.
2. Typing goes to the terminal after MagPlay opens. After a click on MagPlay, its own keys work; after a click on the terminal, typing goes there again.
3. `exit` in the terminal closes everything.

### 4.2 Inside sway

No install needed: in the usual sway session, start the same command from a terminal. It opens as one window.

1. The picture: play the proxy and `5994-g60.mp4` for a minute each. The owner watches: does it flash black, tear or stutter? Twelve screenshots with `grim` in the outer session during play: how many are black? The same paused.
2. `hello` says `software` false, and which backend. sway inside must draw on the GPU too (its log with `-d`).
3. Sound: the flash and the beep of `sync.mp4` together, by eye and ear.
4. The window resized, made full screen and back: the layout follows, and nothing stays black.

### 4.3 Inside the Ubuntu desktop (GNOME)

**Done on a desktop computer on 27 December 2026, so skip it here and install no desktop on the stick.** The report is `MagPlay/2026-12-27_one_window_desktop/REPORT.md` in `odofad/test-evidence`: the picture, the keys and the seeks passed. What it found in MagPlay is mended (issues 10, 11 and 12) and checked again in §4.5; how the window opens, closes and is named is Magvault's.

### 4.4 The cost

CPU at 1× with sound, 30 s each, of MagPlay and of each sway or desktop process apart, MagPlay at the same size in each:

| | MagPlay | inner sway | outer desktop |
|---|---|---|---|
| The proxy, §4.1 (one sway) | | | none |
| The proxy, §4.2 (sway in sway) | | | |
| `5994-g60.mp4`, §4.1 | | | none |
| `5994-g60.mp4`, §4.2 | | | |

And the seeks of §2's first row once in §4.2.

### 4.5 Sound after a pause, and a hidden window

1. While a clip with sound plays, `Space`, wait a second, `Space`: the sound comes back with the picture. Ten times, with pauses of different lengths; the owner listens.
2. While a clip with sound plays in plain sway, go to an empty workspace: after about two seconds the sound stops and the host hears `state` `paused`. Stay 60 s: MagPlay's CPU (`top -b -d 10`) is under 5 % of a core, and its memory does not grow by more than 50 MB. On Intel graphics `VmRSS` does not show the pictures queued for the GPU: take the graphics memory too, as `RETEST.md` beside the desktop report does.
3. Back to its workspace: the picture is there at once, still paused, and `Space` plays on with sound.
4. While a clip plays and is shown for five minutes, it never pauses by itself.

**It passes** when the picture never flashes or stutters to the owner's eye, sound is in step, no key a logger needs is lost, and MagPlay draws on the GPU.

## 5. Report

`MagPlay/docs/tests/2026-12-reverse-threads-stick.md` in `odofad/test-evidence`: the machine, the commit, the sha256, the tables, what the owner saw. §4 gets its own answer: does the one window work on this hardware, straight into it and inside sway, yes or no, and why. Screenshots and logs go beside it. A failed step is a Forgejo issue labelled `bot` and `test-failure`. Tell the owner when it is done.
