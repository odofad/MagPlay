# MagPlay

A light, frame-accurate video player for proxies, written in Rust. Other programs drive it.

MagPlay opens a window, plays one clip at its exact frame rate with every audio channel, and lets the person scrub, step and shuttle through it. It does nothing else: no library, no playlists, no editing. The program that starts it decides what to play and when, and gets told what the person is looking at.

It was made for the Logging screen of [Magvault](https://github.com/odofad/magvault), the camera-media archive, and is meant to be reused by Magvault's sister projects (the Library, and others listed in `project-scope-features.md` in `odofad/database`).

**Status (24 December 2026):** M0 to M5 built and tested on real hardware (`docs/tests/`), the targets met: a seek in 70 ms at worst, 11 % of a core at 25 fps. Left for other hands: Magvault's end-to-end test (M4.7), the PPA upload (M5.2) and a clean install (M5.5). `docs/build-plan.md` has each step; [PLAN.md](PLAN.md) the requirements, design and decisions.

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

From [docs/design-philosophy.md](docs/design-philosophy.md), which follows Magvault's:

- **A player, not an editor.** It never writes the media it plays.
- **The host decides** what plays. MagPlay reports what the person sees.
- **Exact frames, at the exact rate.** Frame N is the frame shown.
- **Every channel, never downmixed.**
- **The protocol is a contract.** Within `magplay/1`, things are only added.
- **Light by default**, **plain text** everywhere, **fail soft, never hang**.

## Building

There is no package yet: you build it from source. You need Ubuntu 26.04 LTS, its Rust (**1.93** or newer), FFmpeg 8.0's libraries, and a GPU with Vulkan, or GL as the fallback.

```sh
sudo apt install cargo rustc clang pkgconf libasound2-dev libavcodec-dev libavformat-dev libavutil-dev libswresample-dev
cargo build --release
sudo install -m 0755 target/release/magplay /usr/local/bin/magplay
```

## Documentation

- [PLAN.md](PLAN.md) — requirements, design, the protocol, milestones and decisions.
- [docs/coding-rulebook.md](docs/coding-rulebook.md), [docs/commit-rulebook.md](docs/commit-rulebook.md), [docs/testing-guidelines.md](docs/testing-guidelines.md) — the house rules, adapted from Magvault's.
- [docs/README.md](docs/README.md) — every other document.

## Licence

Copyright 2026 Painted Dog TV (Pty) Ltd.

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE).

Binary packages link Ubuntu's FFmpeg, which is built under the GPL; a MagPlay binary package as a whole is therefore distributed under the GNU GPL version 3 or later. See `debian/copyright` in the package.
