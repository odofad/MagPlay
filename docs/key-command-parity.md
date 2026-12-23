# Keys and their commands

Coding rulebook §13: a key pressed in MagPlay's window becomes the same `Command` the protocol sends, and runs the same code. This is MagPlay's version of Magvault's `docs/tui-cli-parity.md`. Every key in PLAN §2.10 is here. A new key is added here, with its command, in the same commit.

A key whose command takes a value works the value out from the current state (for example, `Shift+M` sends `mute` set to the opposite of now). The host can turn any key off with `keys` (`own` lists the keys MagPlay keeps, named without Shift: `M`, `Right`, `Space`…; `keys::OWN` is the default list); a key that is off is sent to the host as a `key` event instead. Every key MagPlay does not own is sent to the host, named as `magplay-view/src/keynames.rs` says (M4.2).

Keys are named without Shift unless Shift is written: `m` is the plain key, `Shift+M` is with Shift.

## The keys (decided 18 December 2026)

Built: `Space`, `f` and `Esc` (M1.9, checked on the stick on 23 December 2026); `Shift+M` (M2.4, checked on the stick); `←` `→`, `Shift+←` `Shift+→`, `k` held with `j` / `l` (M3.3, headless so far); `k`, `l` (M3.4, headless so far); `Shift+O` (M3.6, headless so far); `j` (M4.1, headless so far); `key` events and `keys` (M4.2, headless so far). All of PLAN §2.10 is built.

| Key | Command it sends | Value | Common in |
|---|---|---|---|
| `Space` | `toggle` | — | every player and editor |
| `k` | `rate` | `0` (pause; pressing again stays paused) | Resolve, Kdenlive, Shotcut, Premiere, Avid |
| `l` | `rate` | from pause or reverse: `1`; each further press doubles: `2`, `4`, `8`; stays at `8` | Resolve, Kdenlive, Shotcut; frame.io uses the same 1, 2, 4, 8 |
| `j` | `rate` | from pause or forward: `-1`; pressed again: `-2`, and stays at `-2` (reverse goes no faster) | as `l`, capped at 2× |
| `k` held + `l` | `step` | `frames: 1` | Resolve, Shotcut, Final Cut |
| `k` held + `j` | `step` | `frames: -1` | Resolve, Shotcut, Final Cut |
| `→` | `step` | `frames: 1` | Resolve, Kdenlive, Shotcut, Premiere |
| `←` | `step` | `frames: -1` | as `→` |
| `Shift+→` | `step` | one second of frames forward: the clip's rate rounded to whole frames (24 at 23.976, 25, 30 at 29.97, 50, 60 at 59.94) | Resolve, Kdenlive (one second); mpv (one second, exact) |
| `Shift+←` | `step` | the same number of frames back | as `Shift+→` |
| `f` | `window` | `fullscreen`: the opposite of now | mpv, VLC |
| `Esc` | `window` | `fullscreen: false`, **only while full screen**; otherwise `Esc` goes to the host | mpv |
| `Shift+M` | `audio` | `mute`: the opposite of now | `m` in mpv and VLC; moved to `Shift+M` (see below) |
| `Shift+O` | `overlay` | `on`: the opposite of now | `o` in mpv (its on-screen display); moved to `Shift+O` (see below) |

The pressing rules for `j` and `l` follow DaVinci Resolve: the key for the other direction goes straight to 1× that way, rather than slowing down step by step (Shotcut's way). It is the simplest to predict while logging.

## Checked against Magvault

Magvault is the first host. The logger's keys must work from either window, so MagPlay's own keys must not take a key Magvault's Logging screen needs. Checked on 18 December 2026 against Magvault at `122d4e8`: its shared keys (PLAN D8), its Logging key map (PLAN D39, a draft until the Logging mockup is redrawn) and its answers to MagPlay's questions (`docs/magplay-answers.md`, Q10).

| Magvault key | Magvault meaning | In MagPlay's window |
|---|---|---|
| `i` `p` `w` `b` `e` `t` | Logging: the clip's Type (Interview, Presenter, Wildlife, B-roll, Establishing, BTS) | sent to Magvault |
| `o` | Logging: Type Voice-over | **Was MagPlay's overlay key, as in mpv.** The overlay moved to `Shift+O` at Magvault's request; `o` goes to Magvault. |
| `m` | Logging: mark clips (slow motion is now automatic) | sent to Magvault. MagPlay mutes with `Shift+M` (mpv and VLC use `m`). |
| `1`–`5` | Logging: shot size | sent to Magvault |
| `r` then a digit | Logging: rating | sent to Magvault |
| `n`, `Enter` | Logging: next unlogged clip; accept and move on | sent to Magvault |
| `[` `]` | Logging: ±5 s, which Magvault turns into a MagPlay command | sent to Magvault, which sends the command back |
| `Shift+↓`, `↑` `↓`, `PgUp` `PgDn`, `Home` `End`, `Tab` | D8: mark a run, move in a list, panes | sent to Magvault, so the logger can move through clips from the player window |
| `/`, `?`, `F1`, `q` | D8: search, help, quit | sent to Magvault |
| `Esc` | D8: back | sent to Magvault, except while MagPlay is full screen, when it leaves full screen first |
| `Space`, `j` `k` `l`, `←` `→` | Logging: the same playback keys, sent to MagPlay as commands | MagPlay's own, with the same meaning in both windows |

No other clash: `f`, `Esc` (full screen), `Shift+M`, `Shift+O` and `Shift+←` `Shift+→` are free in Logging. Magvault's key map is a draft until its Logging mockup is redrawn; it is checked against this table again then. If a key must still clash, Magvault turns MagPlay's key off with `keys`.

## Commands with no key

The host sends these: `open`, `seek`, `loop`, `audio` channels / map / volume, `keys`, `window` size, `close`, `quit`. Choosing a file, a channel or a size is the host's part (design philosophy §2).
