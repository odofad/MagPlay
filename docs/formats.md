# MagPlay formats

Coding rulebook §21: every format has a version, a round-trip test, and control characters escaped. This is MagPlay's version of Magvault's `docs/formats.md`. The Milestone column says when each format arrived (✓) or arrives. Update this table in the commit that builds or changes a format.

**Columns:**
- **Crosses programs:** written by one program and read by another (MagPlay and its host). These are contracts and only grow (coding rulebook §15).
- **Version:** where the format names itself.
- **Round trip:** the test that writes and reads it back.
- **Recorded:** a reference copy in `tests/contract/`, so any change shows up as a difference.

| Format | Where | Written by | Read by | Crosses programs | Version | Round trip | Recorded | Milestone |
|---|---|---|---|---|---|---|---|---|
| Protocol `magplay/1` (commands, events) | stdin, stdout; JSON Lines, UTF-8 | host (commands), MagPlay (events) | MagPlay, host | yes | `hello` event: `protocol: magplay/1` | every `Command` and `Event` type, through `serde_json` | yes | M0 (types), M1–M4 |
| Log lines | stderr, and the daily file `$XDG_STATE_HOME/magplay/logs/YYYY-MM-DD.log`; Magvault's line format with the time to the millisecond (`2026-12-18T13:58:03.120Z  LEVEL  module  message`) | MagPlay | people, the host's log | yes (a host may keep them) | none: a stream, exempt as Magvault's log files | written and read back, one line per entry, control characters escaped | yes, the lines a transcript expects | M1 |
| Exit codes | process exit status | MagPlay | host | yes | listed with the protocol | — | yes | M1, M4 |
| State file (the window's size) | `$XDG_STATE_HOME/magplay/state.txt`: the line `format: magplay-state/1`, then `key: value` lines; today `size: WxH` (logical pixels). An unknown key is passed over. | MagPlay (`magplay-view/src/state.rs`) | MagPlay | no | `format: magplay-state/1` | written and read back (test `the_state_round_trips_through_its_text`); a broken file is a warning and the defaults; written whole by temporary file and rename | no | M4.4 ✓ |
| Wayland app id `magplay` | the window | MagPlay | compositors' window rules | yes | none: fixed | — | a check in the view's tests | M1 |
| Third-party list | `share/third-party.txt`: one crate per line, name, version, licence | `tests/third-party.sh --update` | the package's copyright file; people | no | `format: magplay-third-party/1` | the script checks it against `Cargo.lock` | no | M0.9 |
| Debian copyright file | `debian/copyright`, DEP-5 (Debian's machine-readable copyright format 1.0): a header with the GPL-3+ terms of the binary in `Comment:`, `Files: *` for MagPlay (Apache-2.0), one stanza per vendored crate, the licence texts | `debian/make-copyright.py`, run by `debian/rules` from `share/third-party.txt` and `vendor/` | Debian tools, lintian, people | yes (installed as `/usr/share/doc/magplay/copyright`) | `Format:` line (DEP-5 1.0) | `tests/debian.sh` builds the package and reads it back; lintian checks the format | no | M5.1 ✓ |
| Magvault proxy (what MagPlay opens) | an MP4 file: H.264 320p, or HQ in H.264 or HEVC, a keyframe every second, closed GOPs, constant frame rate, colour tags, one mono AAC stream per channel, the start timecode as a tag | Magvault's encoder | MagPlay | yes | none: the rules of `docs/proxy-spec.md`, which only gain | `tests/proxy-check.sh` encodes with the sheet's line and checks the result | no | M5.6 ✓ |
| Fixture manifest | `fixtures/out/manifest.txt` | `fixtures/make.sh` | the tests | no (test only) | `format: magplay-fixtures/1` | `tests/fixtures.sh` checks every key against the clips; testing guidelines §5 has the keys | no | M0.5 |

The protocol's full text is `docs/protocol.md` (since M5.4); PLAN §4 points there.
