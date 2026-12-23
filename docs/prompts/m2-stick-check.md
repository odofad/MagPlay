# M2 on the stick: the hardware test of sound

For the Claude Code session on the roaming stick. Written 23 December 2026 by the cloud session, which wrote and pushed the code. Read `CLAUDE.md`, `docs/testing-guidelines.md` §10 and `docs/build-plan.md` (M2) first; `docs/tests/2026-12-m1-stick.md` is the last report and the shape to follow.

## What is built, and how far it was checked

| Step | Checked in the cloud (no sound device) |
|---|---|
| M2.1 the channel list, at most 16, `channels_total` | headless on the 2-, 4-, 8-channel and 4-, 8-, 12-mono-stream fixtures |
| M2.2 audio decode to `f32` at the device's rate, every channel kept | each channel's tone found alone at 48 and 44.1 kHz |
| M2.3 the ring and the sink | two threads agree; the callback's path does not allocate |
| M2.4 the mixer: channels, `mix`, `lr`, volume, mute; `Shift+M` | the tones heard on each side are the ones chosen |
| M2.5 the `cpal` device; `no_device` | the device opens or gives `no_device`; the engine fills the ring; the loop plays and pauses |
| M2.6 the audio clock as master; hand-over with no jump | on manual clocks |
| M2.7 the meters | the peaks match the fixtures' tones; the bars' scale and fall; the shader validates |
| M2.8 the sync test | a minute of `sync.mp4`, every flash within 0.8 frames of its beep, headless |

No sound has been heard yet, and the meters have not been seen.

## Before you start

- Pull `main`. No commits to `main` while this test is open (testing guidelines §10).
- `tests/run.sh full` must pass on the stick.
- `aplay -l` (or `pw-cli ls Node`) shows an output device, and `pipewire-alsa` is installed, so ALSA's default device reaches PipeWire. Headphones are better than speakers for `lr`.

## 1. By ear, in sway

Start MagPlay from a terminal in sway (release build, `--debug`) and type the lines. Record every line to and from it, as last time.

1. **Sound through PipeWire.** `open` `25-g25.mp4` with `play`: two tones (440 and 620 Hz) and a short beep each second, from both speakers. The log's `sound through … at … Hz` line names the device and its rate. No `no_device` after `hello`.
2. **The 8-channel clip** (`ch8.mp4`, one 7.1 stream): `{"cmd":"audio","channels":[N]}` for N = 0 to 7, one at a time: each is one tone alone, on both sides (one channel under `lr` or `mix` plays on both). The tones, in order: 440, 620, 830, 160 (low: the LFE), 1330, 1610, 1910, 2230 Hz.
3. **The 4-mono-stream clip** (`mono4.mp4`, the shape of Magvault's proxies): the same, N = 0 to 3 (440, 620, 830, 1070 Hz).
4. **`lr`:** `{"cmd":"audio","channels":[0,1],"map":"lr"}` on `mono4.mp4`: 440 Hz left, 620 right. Then `"channels":[1,0]`: the same (camera order, not the order asked). Then `[0,1,2,3]`: 440 and 830 left, 620 and 1070 right.
5. **Mute and volume:** `Shift+M` in the window mutes and unmutes (the log shows `key … Audio`); `{"cmd":"audio","volume":0.25}` is clearly quieter, `2` louder; `0` silent.
6. **Pause and play:** sound stops at once on `Space` (no tail) and comes back from where the picture is. After the end, `play` starts both from 0.
7. **The flash and beep by eye and ear:** `sync.mp4` for its whole minute: every white flash lands with its beep; nothing drifts by the end. Then the same at 23.976 (`2397-g24`), 50 and 59.94.
8. **Meters:** with `ch8.mp4` playing, eight bars at the right edge, all green at the same height (the tones are all 0.1), jumping with each beep (channel 3, the LFE, has no beep: its bar does not jump). With `audio channels [2]` and mute, all eight bars still show. Screenshot, tiled and full screen (`grim`). On pause the bars fall to nothing within a second.
9. **A real proxy with camera sound** (Q18): if one is on the stick, open it, choose each channel, and say what is heard.
10. **Hand-over:** while `sync.mp4` plays, `Shift+M` at a flash: the picture goes on without a jump and the next flashes keep their place; unmute: the same.

Note CPU while `ch8.mp4` plays at 1× (`top`), and any `sound underran` line in the log.

## 2. Report

`docs/tests/2026-12-m2-stick.md` as last time: host, sound device and PipeWire version, what passed, what failed with the commit, the screenshots under `docs/tests/assets/2026-12-m2-stick/`. If everything passed, mark M2.7's "stick pending" ✓ and M2 done in `docs/build-plan.md` in the same commit, and tell the owner. The cloud session fixes what failed.
