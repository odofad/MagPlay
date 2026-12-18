# Keys and their commands

Coding rulebook §13: a key pressed in MagPlay's window becomes the same `Command` the protocol sends, and runs the same code. This is MagPlay's version of Magvault's `docs/tui-cli-parity.md`. Every key in PLAN §2.10 is here. A new key is added here, with its command, in the same commit.

A key whose command takes a value works the value out from the current state (for example, `Shift+M` sends `mute` set to the opposite of now). The host can turn any key off with `keys`; a key that is off is sent to the host as a `key` event instead. Every key MagPlay does not own is sent to the host.

Keys are named without Shift unless Shift is written: `m` is the plain key, `Shift+M` is with Shift.

## The keys (decided 18 December 2026)

| Key | Command it sends | Value | Common in |
|---|---|---|---|
| `Space` | `toggle` | — | every player and editor |
| `k` | `rate` | `0` (pause; pressing again stays paused) | Resolve, Kdenlive, Shotcut, Premiere, Avid |
| `l` | `rate` | from pause or reverse: `1`; each further press doubles: `2`, `4`, `8`; stays at `8` | Resolve, Kdenlive, Shotcut; frame.io uses the same 1, 2, 4, 8 |
| `j` | `rate` | from pause or forward: `-1`; further presses stay at `-1` until reverse above 1× is decided (PLAN §10), then `-2`, `-4`, `-8` as `l` | as `l` |
| `k` held + `l` | `step` | `frames: 1` | Resolve, Shotcut, Final Cut |
| `k` held + `j` | `step` | `frames: -1` | Resolve, Shotcut, Final Cut |
| `→` | `step` | `frames: 1` | Resolve, Kdenlive, Shotcut, Premiere |
| `←` | `step` | `frames: -1` | as `→` |
| `Shift+→` | `step` | one second of frames forward: the clip's rate rounded to whole frames (24 at 23.976, 25, 30 at 29.97, 50, 60 at 59.94) | Resolve, Kdenlive (one second); mpv (one second, exact) |
| `Shift+←` | `step` | the same number of frames back | as `Shift+→` |
| `f` | `window` | `fullscreen`: the opposite of now | mpv, VLC |
| `Esc` | `window` | `fullscreen: false`, **only while full screen**; otherwise `Esc` goes to the host | mpv |
| `Shift+M` | `audio` | `mute`: the opposite of now | `m` in mpv and VLC; moved to `Shift+M` (see below) |
| `o` | `overlay` | `on`: the opposite of now | mpv (`o` shows its on-screen display) |

The pressing rules for `j` and `l` follow DaVinci Resolve: the key for the other direction goes straight to 1× that way, rather than slowing down step by step (Shotcut's way). It is the simplest to predict while logging.

## Checked against Magvault

Magvault is the first host. The logger's keys must work from either window (PLAN §8), so MagPlay's own keys must not take a key Magvault's Logging screen needs. Checked on 18 December 2026 against Magvault at `d0af7dc`: its shared keys (PLAN D8), the Logging keys in `src/tui/server/logging/keys.rs`, and the Logging mockup.

| Magvault key | Magvault meaning | In MagPlay's window |
|---|---|---|
| `m` | Logging: toggle slow motion | **Clash with mute in mpv and VLC.** MagPlay mutes with `Shift+M` instead, so `m` goes to Magvault. Slow motion is pressed far more often than mute while logging. |
| `0`–`5` | Logging: rating | sent to Magvault |
| `t`, `c`, `v`, `d`, `r` | Logging: tags field, complete, revert, details, reload | sent to Magvault |
| `[` `]` | Logging: previous / next unlogged clip | sent to Magvault (mpv uses them for speed; MagPlay does not) |
| `↑` `↓`, `PgUp` `PgDn`, `Home` `End`, `Tab`, `Enter` | D8: move in a list, panes, open | sent to Magvault, so the logger can move through clips from the player window |
| `/`, `?`, `F1`, `1`–`9`, `q` | D8: search, help, panes, quit | sent to Magvault |
| `Esc` | D8: back | sent to Magvault, except while MagPlay is full screen, when it leaves full screen first |
| `Space` | D8: mark in a list | MagPlay's play / pause. Magvault's Logging mockup already gives `Space` to the player when the player has focus. |
| `←` `→` | Magvault: previous / next pane | MagPlay's frame step. Magvault's Logging mockup gives the arrows to the player when it has focus (it proposed 5 s; that mockup predates MagPlay). |

No other clash: Magvault's Logging screen does not use `j`, `k`, `l`, `f`, `o` or `Shift+←` `Shift+→`. When Magvault adds Logging keys, it checks them against this table; if one must clash, Magvault turns MagPlay's key off with `keys`.

## Commands with no key

The host sends these: `open`, `seek`, `loop`, `audio` channels / map / volume, `keys`, `window` on_top / geometry, `close`, `quit`. Choosing a file, a channel or a geometry is the host's part (design philosophy §2).
