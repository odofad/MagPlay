# Keys and their commands

Coding rulebook §13: a key pressed in MagPlay's window becomes the same `Command` the protocol sends, and runs the same code. This is MagPlay's version of Magvault's `docs/tui-cli-parity.md`. Every key in PLAN §2.10 is here. A new key is added here, with its command, in the same commit.

A key whose command takes a value works the value out from the current state (for example, `M` sends `mute` set to the opposite of now). The host can turn any key off with `keys`; a key that is off is sent to the host as a `key` event instead.

| Key | Command it sends | Value | Status |
|---|---|---|---|
| `Space` | `toggle` | — | as PLAN |
| `K` | `rate` | `0` | as PLAN |
| `L` | `rate` | proposed: from pause or reverse, `1`; then each press doubles, `2`, `4`, `8`, and stays at `8` | **proposed** (PLAN §10) |
| `J` | `rate` | proposed: from pause or forward, `-1`; further presses stay at `-1` until reverse above 1× is decided | **proposed** (PLAN §10) |
| `→` | `step` | `frames: 1` | as PLAN |
| `←` | `step` | `frames: -1` | as PLAN |
| `Shift+→` | `step` | proposed: the rate rounded to whole frames forward (24 at 23.976, 30 at 29.97, 60 at 59.94) | **proposed** (PLAN §10) |
| `Shift+←` | `step` | proposed: the same number of frames back | **proposed** (PLAN §10) |
| `F` | `window` | `fullscreen`: the opposite of now | as PLAN |
| `M` | `audio` | `mute`: the opposite of now | as PLAN |
| `O` | `overlay` | `on`: the opposite of now | as PLAN |

Commands with no key (the host sends them): `open`, `seek`, `loop`, `audio` channels / map / volume, `keys`, `window` on_top / geometry, `close`, `quit`. These need no key: choosing a file, a channel or a geometry is the host's part (design philosophy §2).
