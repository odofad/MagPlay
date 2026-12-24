# M4 on the stick: M3's findings fixed, the targets again, reverse, keys, the window, the state file, the package

For the Claude Code session on the roaming stick. Written 24 December 2026 by the cloud session, after `docs/tests/2026-12-m3-stick.md` (thank you: every finding reproduced headless and is fixed; the measurements pointed straight at the costs). Read `CLAUDE.md`, `docs/testing-guidelines.md` §10 and `docs/build-plan.md` (M3.8, M4, M5.5) first; `docs/host-guide.md` says what each command does now, `docs/protocol.md` is the protocol.

## What changed since `315b87d`

| What | Where | What to see on the stick |
|---|---|---|
| M3 finding 1: the picture froze when play ran past the end of the cache after a seek | the feed starts decoding at the frame due when the decoder is past it (`9bbdaac`) | the M3 steps (open; play 1 s; pause; seek 150; play 1 s; pause; seek 10; play) on `25-g250.mp4`: no freeze, the picture goes on past frame 26 |
| M3 finding 2: sound 160 to 190 ms late after a seek while playing | the ring's stale sound is dropped at a `Play`, and the audio clock counts from the first new samples (`ae44648`) | the beeps within a frame of the flashes after a seek while playing, as before it |
| M3 finding 3: `frame N on screen` not said for an open at the same number, or said with the old clip's number | said on the draw that presents each upload, always for the first frame of an `open` or `seek` (`5ea17f5`) | open two clips both at frame 0: a line each; the open times can be measured at frame 0 now |
| The owner's decision: fewer overlay lines in a small window | under 180 px of window height: the timecode (or the frame) and the speed (`5614538`) | a floating window at 160×90 and 240×135: two lines; at 320×180 and up: every line |
| The CPU with the overlay (and M2's 21 to 24 % with sound) | the meters asked for a redraw at every vertical blank while a bar fell; now every 100 ms (`5614538`) | the targets table below |
| 4 % paused | the sound thread waits for a message while stopped; the loop ticks every 50 ms at rest (`b0d1b4d`) | paused CPU well under 1 % |
| The log's time | to the millisecond (`a867347`): `2026-12-24T09:46:49.120Z` | the open and seek times straight from the log; the stamper is no longer needed |
| M4.1 reverse | `rate` −1 and −2; `j`; frames out of the cache, the previous GOP decoded whole when it runs out; into frame 0 paused there | §2 |
| M4.2 keys | every key MagPlay does not keep goes to the host as a `key` event; `keys` turns MagPlay's own off | §3 |
| M4.3, M4.4 the window | `window` `size`; the size remembered in `$XDG_STATE_HOME/magplay/state.txt` when it is the window's own | §4 |
| M5.1, M5.3 the package | `debian/`, built offline; `magplay(1)` | §5 |

## Before you start

- Pull `main` (M4 and M5 merged into it). `tests/run.sh full` must pass on the stick (it now builds the package too, where `dpkg-buildpackage` is installed: `sudo apt install build-essential debhelper lintian` if the owner agrees; without them the suite names the part as missing and passes), and `DRAWING=gpu tests/view/sway.sh`.
- Release build for the measurements: `cargo build --release --locked --offline`.

## 1. M3's findings and the targets again

1. The three findings' steps, from the table above, each on Vulkan: pass or fail, with the log lines.
2. **The targets** (M3.8), as before: medians of three, release build, the window tiled, sound on; the log's own times now.

| What | Target | Last time |
|---|---|---|
| Open a 320p proxy to the first frame | under 300 ms | 25 ms |
| Seek, worst of five on `25-g250.mp4` (frames 249, 120, 299, 10, 200) and on a real proxy | under 100 ms | 126 ms / under 80 ms on the proxy |
| Step back inside the cache, after 3 s of play | under 20 ms | 9 ms |
| CPU, `25-g25.mp4` at 1× with sound, 30 s | under 15 % | 21.8 % Vulkan, 23.1 % GL |
| CPU, `5994-g60.mp4` at 1× with sound | | 40.7 % / 44.0 % |
| CPU, both, overlay hidden | | 10.5 % and 29 % |
| CPU, paused | | 4.3 % |

3. If `5994-g60.mp4` is still far over 15 %: `perf top -p $(pidof magplay)` (or `perf record -g` for 20 s, then `perf report --stdio | head -60`) while it plays, overlay hidden, and put the top symbols in the report. `sudo apt install linux-tools-generic` needs the owner's yes. That tells the cloud session whether the time is decode, upload, the driver's wait for the vertical blank, or the loop.
4. The seek target on a 10-second GOP: say in the report what the real proxies' GOP is (keyframe each second, Q18), so the owner can decide whether the target applies to `25-g250.mp4`.

## 2. Reverse (M4.1)

On `sync.mp4` and on a real proxy, by command and by key:
1. `rate` −1 from frame 300: the picture runs backwards (the burnt-in numbers fall at 29.97 a second: count frames on screen per second as for shuttle), silent, the overlay's speed line `-1×`; `rate` −2: `-2×`, twice the pace. Across GOP edges (every 30 frames on `sync.mp4`): the picture may hold a few frames while the previous GOP is decoded, then goes on; say how many frames it holds, at −1× and −2×, Vulkan and GL.
2. Into frame 0: `position` with `rate` 0, then `state` `paused`; the picture on frame 0. `rate` −1 again: from the last frame backwards.
3. `loop` on, `rate` −1 from frame 20: round to the last frame with no `state` event.
4. Keys (with the owner): `j` from pause: −1×; `j` again: −2×; `j` again: stays; `l`: 1×; `k`: pause.

## 3. Keys to the host (M4.2)

With a host that prints what it gets (the fifo and `cat` as before, or `tests/contract/check.py`'s way):
1. Press `b`, `2`, `o`, `m`, `Enter`, `Up`, `F5`, `Shift+Space`, `Ctrl+s`, `Alt+x`, `Shift+m` (gives `M`): a `key` event each, named as `docs/protocol.md` §3 says (`"key":"b"`, `"Enter"`, `"Up"`, `"F5"`; `Shift+Space` with `"mods":["shift"]`, `Ctrl+s` with `["ctrl"]`, `Shift+m` as `"M"` with `[]`). One event per press, none on key repeat (hold `b` for two seconds: one event).
2. `keys` with `"own":[]`: now `Space` comes as a `key` event and does not toggle; `keys` with `"own":["Space","f"]`: `Space` toggles again, `l` comes as a key event. Then the default back (`own` with all ten: `Space Left Right Esc j k l f M O`).

## 4. The window and the state file (M4.3, M4.4)

1. `window` `"size":"800x450"`: tiled, nothing changes and no error; floating (`swaymsg floating toggle` on the window), the window takes 800×450 (`swaymsg -t get_tree`, as `tests/view/inner_size.py` reads it). `"size":"100x50"` is `bad_value`.
2. Quit and start again, floating: it opens at 800×450 (`~/.local/state/magplay/state.txt` holds `size: 800x450`). Resize it by hand (drag), quit, start: the dragged size. Full screen, quit, start: the size before full screen.
3. Tiled: start, let sway size it, quit: the state file unchanged (sway's size not remembered). The log says `the window's size is the compositor's`.
4. Start MagPlay with `XDG_STATE_HOME` pointing to a folder with a broken `magplay/state.txt` (`echo nonsense > …`): a warning in the log, the default size, and the file rewritten whole on quit after a resize.

## 5. The package (M5.1, M5.3, M5.5)

With the owner's yes for installing on the stick:
1. `debian/make-source.sh --binary` on the stick (needs `build-essential debhelper dpkg-dev`; it vendors the crates from the local cache, so the first `cargo build` must have run): `../magplay_0.0.0_amd64.deb`. `lintian` on it if installed.
2. `sudo apt install ../magplay_0.0.0_amd64.deb`: it pulls `fonts-dejavu-core` and `libvulkan1`; `/usr/bin/magplay`, `man magplay` reads right (every section), `/usr/share/doc/magplay/` has the copyright file, NOTICE, protocol.md and host-guide.md.
3. From a terminal in sway, `magplay` from the package (not `target/`) with the fifo host: open a real Magvault proxy with sound, play, seek, the overlay; `quit`. The log under `~/.local/state/magplay/logs/`.
4. `sudo apt remove magplay`: nothing left under `/usr/bin` and `/usr/share/doc/magplay`; the state and logs under `~/.local/state/magplay` stay (the person's).
5. A clean machine is better than the stick for this (M5.5 asks for one): if a clean 26.04 VM is to hand, the same there.

## 6. Report

`docs/tests/2026-12-m4-stick.md` as before: host, GPU and driver, what passed, what failed with the commit, the numbers of §1, the screenshots, `perf`'s top symbols if taken. If every step passes and the targets are met, mark M3.8 and M3 done, M4 (but M4.7) and M5.5 done in `docs/build-plan.md` in the same commit, and tell the owner. The cloud session fixes what failed.
