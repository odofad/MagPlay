# Captures of the M3 stick test, 24 December 2026

Host: Dell OptiPlex 3060, Intel UHD Graphics 630, one 1920×1080 screen on HDMI. sway 1.11, MagPlay tiled at 640×1032 beside a terminal. Vulkan unless the name says GL. Taken with `grim`.

| File | What it shows |
|---|---|
| `cap-seek-paused.png` | `25-g250.mp4` after `seek` 200, 7, 299 and `seconds` 3.5: the burnt-in numbers 200, 7, 299, 87 (the picture only) |
| `cap-finding1-frozen.png` | finding 1: playing, the overlay at frame 26 and then 54, the picture still on frame 7 |
| `cap-shuttle-speed.png` | the overlay's speed line at 1×, 2×, 4×, 8× on `sync.mp4` |
| `cap-timecode.png` | `2997-g30.mp4` at frame 60, `00:09:00;02`; `colour-bt709.mp4` with `start_tc` at frame 5, `01:00:00:05` |
| `cap-overlay-tiled.png` | `25-g25.mp4` with the title `Kgalagadi – Ñandú Été`, playing, tiled: five lines above the picture, the meters at the right |
| `cap-overlay-full.png`, `cap-overlay-off.png` | the same in full screen, and with `overlay` off (no text, no meters) |
| `cap-overlay-gl.png` | GL: `2997-g30.mp4` at frame 60 with the title |
| `cap-meters-playing.png` | `sync.mp4` playing: the two 6 px meters at the right edge |
| `small-160x90.png`, `small-240x135.png`, `small-320x180.png` | `sync.mp4` playing in a floating window with no border, at each size, as taken |
| `cap-small-sizes-x4.png` | the three side by side, each scaled to 640×360 without smoothing (§1.6) |
| `cap-finding3-open.png` | finding 3: `colour-bt709.mp4` opened (the log said `frame 25 on screen`), then `four-three.mp4` (logged `frame 0`), both pictures right |

Text: `targets.txt` (every M3.8 number, each round), `beeps.txt` (each beep in four recordings against the frame on screen: finding 2), `transcript-vk.txt`, `transcript-gl.txt`, `transcript-vk2.txt`, `transcript-keys.txt` (every line to and from MagPlay with its time to the millisecond, and its log).
