# Captures of the M1 stick test, 23 December 2026

Host: Dell OptiPlex 3060, Intel UHD Graphics 630, one 1920×1080 screen on HDMI. Session: sway 1.11, on the host's own screen. Backend: Vulkan on the Intel GPU unless the line says otherwise. Taken with `grim`, at the screen's full size.

| File | State | Window size |
|---|---|---|
| `cap-four-three-tiled.png` | `four-three.mp4` paused at frame 10: bars at the sides | tiled, the whole screen |
| `cap-colour-bt709-tiled.png` | `colour-bt709.mp4` paused at frame 10 | tiled, the whole screen |
| `cap-colour-bt601-tiled.png` | `colour-bt601.mp4` paused at frame 10, a terminal tiled beside it | tiled, half the screen |
| `cap-colour-none-tiled.png` | `colour-none.mp4` paused at frame 10, two terminals beside it | tiled, a third of the screen |
| `cap-size-640x360.png` … `cap-size-160x90.png` | `sync.mp4` playing, floating, at each size asked for; sway's title bar takes 25 pixels of each | floating |

Not captured: `colour-full.mp4` and `hq-hevc10.mp4` (`grim` found no screen: the owner had switched to the text console for a moment), full screen (the owner pressed `f` while watching; nothing was timed to catch it), and GL (watched only).

Text: `host-transcript.txt` (every line in both directions and MagPlay's log, seconds since each start), `sway-gpu.txt` (`tests/view/sway.sh` with sway drawing on the GPU), `sway-as-committed.txt` (the script as committed, finding 1).
