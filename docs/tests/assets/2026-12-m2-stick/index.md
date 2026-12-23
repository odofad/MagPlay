# Captures of the M2 stick test, 23 December 2026

Host: Dell OptiPlex 3060, Intel UHD Graphics 630, one 1920×1080 screen on HDMI. Session: sway 1.11 on the host's own screen (the second text console). Backend: Vulkan on the Intel GPU, surface `Bgra8Unorm`, `Fifo`. Taken with `grim`.

| File | State | Window |
|---|---|---|
| `cap-meters-ch8-tiled.png` | `ch8.mp4` playing, all 8 channels heard, frame 46: eight green bars at the right edge, the same height | tiled, 640×1032 |
| `cap-meters-ch8-strip.png` | the right 90 pixels of the same window, ten captures 0.25 s apart: green bars, two flash frames (white) where seven bars jump to red and the fourth (LFE, no beep) does not, then a pause (the owner's `Space`) where the bars fall to nothing within 0.5 s | tiled |
| `cap-meters-ch2-muted.png` | `ch8.mp4` with only channel 2 chosen and muted, frame 43: all eight bars still shown | tiled, 640×1032 |
| `cap-meters-ch8-full.png` | `ch8.mp4` at flash frame 75, full screen (sway's `fullscreen enable`): seven bars in yellow, the fourth lower | full screen, 1920×1080 |

Text: `host-transcript.txt` (every line to MagPlay with its time, its replies and events, its log), `resume-from-zero.txt` (finding 1: each burst of audio decoded from sample 0, and the measure on a 6-minute proxy).
