# MagPlay

A light, frame-accurate video player for proxies, written in Rust. Other programs drive it.

MagPlay opens a window, plays one clip at its exact frame rate with every audio channel, and lets the person scrub, step and shuttle through it. It does nothing else: no library, no playlists, no editing. The program that starts it decides what to play and when, and gets told what the person is looking at.

It was made for the Logging screen of [Magvault](https://github.com/odofad/magvault), the camera-media archive, and is meant to be reused by Magvault's sister projects (the Library, and others listed in `project-scope-features.md` in `odofad/database`).

**Status (24 December 2026):** version 1 is built and tested on real hardware, with its targets met: a clip opens in 21 ms, a seek takes 70 ms at worst, and playing a 320p proxy with sound and the overlay takes 11 % of one core. The Ubuntu package is being prepared.

This branch is the released program and its documentation for host authors. Development (the plan, the house rules, the build plan, the hardware test reports and the audits) happens on the `dev` branch.

## What it does

- Plays a clip at its **exact frame rate** (23.976, 25, 29.97, 50, 59.94…), with no conversion.
- **Frame-accurate**: seek to a frame number and the picture shown is that frame. Step one frame forward or back.
- **j / k / l shuttle**: forward at 1×, 2×, 4× and 8×, reverse at 1× and 2×.
- **Every audio channel**: shows a meter per channel and lets the person choose what they hear. For example, solo the lav on channel 2 of an interview.
- **Timecode, frame number and time** in an overlay.
- **Driven by another program** through one-line JSON messages on standard input and output (protocol `magplay/1`). Rust programs can also embed it as a library.
- **Light**: a 320p proxy plays on one CPU core with room to spare. The picture is drawn on the GPU through `wgpu` (Vulkan, with a GL fallback).

## What it is not

- Not a media library, a playlist player or an editor. No in and out points, no exports. The calling program can build those.
- Not a network client: it plays local files. A program that has its media elsewhere copies it locally first.
- Never writes to the media it plays.

## How a program uses it

```text
host program                      magplay
  start `magplay` as a child ──►  {"event":"hello","protocol":"magplay/1",…}
  {"cmd":"open","path":"/cache/A001.mp4","start_tc":"10:04:12:05"}
                                  {"event":"opened","frames":1520,"fps":"25/1",…}
  {"cmd":"play"}            ──►   {"event":"position","frame":12,"tc":"10:04:12:17",…}
  {"cmd":"step","frames":-1}──►   {"event":"position","frame":11,…}
  (the person presses `b` in the player window)
                                  {"event":"key","key":"b"}
```

The full protocol, with an example of everything from the tests, is [docs/protocol.md](docs/protocol.md); what MagPlay does with each command, with the test that checks it, is [docs/host-guide.md](docs/host-guide.md).

A host's own tests run `magplay --headless`: no window, no sound device, the same events on every machine. `--debug` adds the debug lines to the log.

## Design principles

Following Magvault's:

- **A player, not an editor.** It never writes the media it plays.
- **The host decides** what plays. MagPlay reports what the person sees.
- **Exact frames, at the exact rate.** Frame N is the frame shown.
- **Every channel, never downmixed.**
- **The protocol is a contract.** Within `magplay/1`, things are only added.
- **Light by default**, **plain text** everywhere, **fail soft, never hang**.

## Building

The target is Ubuntu 26.04 LTS, as for the whole Magvault suite: FFmpeg 8.0's libraries from the system (`libavcodec-dev`, `libavformat-dev`, `libswresample-dev`, `libswscale-dev`, `libavutil-dev`), ALSA (`libasound2-dev`), a GPU with Vulkan or GL, and the DejaVu fonts for the overlay. Rust edition 2021, minimum Rust **1.93** (the Rust Ubuntu 26.04 ships).

```sh
cargo build --release --locked
target/release/magplay --headless   # then type {"cmd":"quit"}
```

`cargo test` runs the unit tests; `tests/run.sh fast` the whole fast suite, once `fixtures/make.sh` has made the test clips (it needs `ffmpeg`). The Debian package is built by `debian/make-source.sh`; the manual page is `share/magplay.1`.

## Documentation

- [docs/protocol.md](docs/protocol.md) — the protocol `magplay/1`, every command and event with an example.
- [docs/host-guide.md](docs/host-guide.md) — what MagPlay does with each command, as built.
- [docs/proxy-spec.md](docs/proxy-spec.md) — what a proxy must be, with `tests/proxy-check.py` to check one.
- [docs/README.md](docs/README.md) — every other document.

## Licence

Copyright 2026 Painted Dog TV (Pty) Ltd.

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE).

Binary packages link Ubuntu's FFmpeg, which is built under the GPL; a MagPlay binary package as a whole is therefore distributed under the GNU GPL version 3 or later. See `debian/copyright` in the package.
