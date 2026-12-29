# Driving MagPlay from a host

How a host program (Magvault's Logging screen, a test script, anything that starts the `magplay` binary) connects to MagPlay and what it sees, **as built**. `docs/protocol.md` is the protocol `magplay/1` (PLAN §4 points there); this page is the behaviour around it: what happens in which order, what a host must do, and what is not built yet. Every change a host can see updates this page in the same commit (`CLAUDE.md`). Each statement names the build step that made it so, and the test that holds it.

Last brought up to date: 27 December 2026, sound after `toggle`, and a playing clip pauses when the window is hidden.

## 1. Starting MagPlay

- The host starts `magplay` as a child process with its standard input and output as pipes. Standard error is MagPlay's log (see section 10); the host may leave it or capture it. *(M1.6)*
- Switches: `--debug` (debug lines in the log), `--headless` (no window and no sound device: section 11). Any other switch: MagPlay logs it and exits with 2 before writing anything to standard output. *(M1.6, M2.5; tests `an_unknown_switch_is_named`, transcript `unknown_switch`)*
- **The first line on standard output is `hello`**, once the window can draw. It names the protocol (`magplay/1`), MagPlay's version, the backend drawing (`vulkan` or `gl`) and whether the CPU draws (`software: true`): a host may show a note then. *(M1.7; transcript `hello_then_quit`)*
- If there is no Wayland session, or no adapter that can draw to the window, there is **no `hello`**: one `error` with code `no_display` or `no_gpu` and `id` null, then exit 1. The host carries on without a player. *(M1.7; transcript `no_wayland_session`)*
- **Right after `hello`, at most one line before any reply:** `error` `no_device`, `id` null, when there is no sound output device. MagPlay then plays silent, on its monotonic clock, and everything else works. It is said once per run, never per `open`. *(M2.5; test `no_device_is_said_once_after_hello_and_magplay_plays_silent`)*
- Startup takes under a second; the host should wait for `hello` before sending commands, though commands sent earlier are read and answered in order once MagPlay is up.

## 2. The conversation

- One JSON object a line, UTF-8, newline-ended. The last line may lack its newline. A line is at most 64 KiB; a longer one is refused whole with `bad_command` (`id` null) and reading goes on. *(M1.6; tests `a_line_over_the_limit_is_dropped_whole_and_reading_goes_on`)*
- A line that is not UTF-8, not JSON, not an object or not a known command gets `error` `bad_command`, with the line's `id` when one could be read, `id` null otherwise. A known command with a field that will not do (`rate` 3, `step` with text, `open` with no `path`) gets `bad_value`. MagPlay never exits over a bad line. *(M1.6, M3.4; transcripts `lines_that_are_not_commands`, `shuttle_forward`)*
- **A field MagPlay does not know, in a command it does, is passed over**: no error, no log line, whatever its name, type or depth, so a newer host may send fields an older MagPlay lacks and it plays on. It rescues nothing: a missing or wrong known field is still `bad_value`, and an unknown command is `bad_command`. Because a typo in a field's name is not told, a host checks a field by `hello`'s `version`, by its effect in the events, or by a transcript of its own against `--headless`. The host passes over fields and events it does not know, the same way. The full rule, with its reasons, is `docs/protocol.md` section 7 (the owner's decision of 24 December 2026). *(M0.9; transcript `unknown_fields`; test `unknown_fields_are_ignored`)*
- `id` is a number or a string, echoed as sent. A command without `id` gets no `ok`; its errors still come, with `id` null.
- **Order of replies:** the events a command causes come first, then its `ok`. A command that fails gives only its `error`, and changes nothing. Example: `open` → `opened`, `state`, `position`, `ok`. *(M1.6; test `a_commands_events_come_before_its_ok`)*
- Commands are answered in the order sent, one at a time. Between commands MagPlay sends events of its own: `position` while playing, `state` at the end, `key`, and `decode_failed` (section 7).
- Keys pressed in MagPlay's window that it handles itself (section 8) become the same commands, with no `id`: their events arrive like any other, with no `ok`. *(M1.9; test `keys_go_the_same_way_as_lines_with_no_ok`)*

## 3. Opening a clip

- `open` with `path` (absolute, or relative to MagPlay's working directory), optionally `frame` to start there and `play: true` to start playing. `title` is the overlay's title line for this clip (none without it; `overlay` can change it). `start_tc` (`HH:MM:SS:FF`, or `;FF` for drop-frame) is frame 0's timecode **when the file has no timecode tag**; a file's tag always wins. A `start_tc` that is not a timecode, or does not exist at the clip's rate (drop-frame is only at 29.97 and 59.94; frame 25 at 25 fps; a dropped label such as `00:01:00;00`), answers `bad_value` and the clip before stays open. A tag the file carries that will not do is logged and passed over, and the clip has no timecode. *(M3.5; test `timecode_comes_from_the_tag_else_start_tc_else_none`; transcript `seek_by_timecode`)*
- Replies: `opened`, then `state` (`paused`, or `playing` with `play: true`), then `position`, then `ok`. The first frame reaches the screen a little after `ok` (section 10 says how to wait for it in a test). *(M1.5, M1.9)*
- `opened` lists `path`, `frames`, `fps` (a rational string such as `30000/1001`), `duration_s`, `width`, `height`, `timecode` (the file's start timecode or null), and `audio`: every channel of every audio stream, in flat order (stream 0's channels, then stream 1's…), each `{stream, channel, layout_name}`. **At most 16 are listed and played**; `channels_total` says how many the file has, so a host can show "16 of 24". A Magvault proxy since its D54 lists one `mono` entry per source channel: flat channel *n* is the camera's CH*n*+1. *(M2.1; test `a_clip_with_more_than_16_channels_lists_the_first_16_and_says_how_many`)*
- A `frame` past the end is clamped to the last frame, and `position` shows the clamp. *(M1.5; transcript `open_at_a_frame_and_past_the_end`)*
- Errors: `not_found` (no such file), `unreadable` (a folder, a file that is not media, a file whose length cannot be worked out), `no_video` (sound only). The clip open before stays open. *(M1.2; transcript `open_errors`)*
- Opening replaces the clip; the previous clip's `closed` is not sent. A clip with no audio opens and plays silent, with no error. *(M2.5; test `a_clip_with_no_audio_plays_silence_and_ends_without_complaint`)*
- A file whose frame rate varies (a phone's recording) opens with the average rate as `fps`; frame numbers then follow that rate. *(Seen on the stick, 23 December 2026.)*

## 4. Playing

- `play`, `pause`, `toggle`: `state` when it changes, then `position`, then `ok`. `play` when already playing is `ok` with nothing else. *(M1.5)*
- `position` comes with every change while paused, and **at most ten times a second** while playing: `frame`, `seconds`, `tc` (the frame's timecode as a string, `;` before the frames when drop-frame, or null when the clip has none), `rate` (0 paused, 1 playing). A host that wants every frame reads `frame` from `position`, not a count of events. *(M1.5; test `position_goes_out_at_most_ten_times_a_second_while_playing`)*
- At the last frame: `position`, then `state` `ended`. `play` after the end starts again from frame 0. *(M1.5)*
- `loop` with `on` true makes the frame after the last frame 0 (backwards, the frame before frame 0 the last), with no gap in the clock and no `state` event: playing goes on, `position` shows the frame going round, and sound starts again from the picture. It is a setting, kept from one clip to the next and across `close`; reply `ok` and nothing else. Turned on after the end, the clip stays ended until `play`; turned off mid-round, the round ends as usual. *(M3.7; transcript `loop_is_a_setting`; test `looping_the_frame_after_the_last_is_frame_0_with_no_gap_in_the_clock`)*
- The frame due is worked out against the master clock: the sound device's clock while sound plays unmuted at 1×, the monotonic clock otherwise, and the hand-over between them never moves the picture back. *(M2.6; test `sound_is_the_master_clock_while_it_plays_and_hand_over_makes_no_jump`)*
- While decoding is behind, the picture waits for the frame due and shows it when it comes; frames already late are passed over, never shown. *(M1.9)*
- Starting play (`play`, `toggle` or `rate` 1), or opening at a frame, starts sound from just before that position; the start of the file is not decoded again. *(fix of 23 December 2026; tests `a_decoder_started_at_a_time_gives_samples_from_just_before_it_not_from_the_start`, `play_and_toggle_start_sound_from_the_frame_due_and_pausing_stops_it`)*

## 4a. Seeking

- `seek` with exactly one of `frame`, `seconds` or `tc`. Reply: `position`, then `ok`. Paused stays paused; playing goes on from there, picture and sound: the sound of the place before is dropped from the ring, not played out, and the audio clock counts from the first new samples, so the beeps stay within a frame of the picture after the seek as before it (M3's finding 2, 24 December 2026). After the end, a seek pauses at the frame. *(M3.1; transcript `seek_by_frame_and_seconds`; test `after_a_seek_while_playing_the_beeps_stay_within_a_frame_of_the_flashes`)*
- `seek` by `tc` takes the clip's own timecode, written as `position` shows it (`;` on a drop-frame clip, `:` otherwise; the other mark is `bad_value`, as is a dropped label or a frame past the rate). A timecode before the clip's start is taken as the next day's (a clip across midnight); past the end, the last frame. A clip with no timecode answers `bad_value`. Timecode counts at the nominal rate (24 at 23.976, 30 at 29.97, 60 at 59.94) and wraps at 24 hours. *(M3.5; test `seek_by_timecode`; transcript `seek_by_timecode`)*
- Past the last frame is the last frame; `seconds` gives the frame showing at that time (rounded down: 3.5 s at 25 fps is frame 87, which shows from 3.48 s; the time a `position` gave reads back as its frame); a negative time or two targets at once is `bad_value` and nothing changes.
- A seek decodes from the keyframe at or before the frame; on a Magvault proxy (a keyframe each second) that is under a second of decoding. The frame reaches the screen a little after `ok`, as on `open`.
- The video decoder decodes frames on several threads at once (FFmpeg's frame threading, one thread a core), so the run-up to a seek inside a long GOP goes faster with more cores: on the test machine's six, a seek in a ten-second GOP took 53 ms against 126 ms on one thread. On a proxy with a keyframe every second (`docs/proxy-spec.md` V6) both are well under the target (33 and 44 ms at worst), and the threads cost 0.7 to 1.6 points of a core at 1×. `MAGPLAY_DECODE_THREADS` sets the count for a measurement, 0 to 16 (`0` is one a core, the default; `1` is a single thread; outside that is a warning and not used). What a proxy must be for the targets to hold is `docs/proxy-spec.md`, with `tests/proxy-check.py` to check one. *(26 December 2026)*

## 4b. Stepping

- `step` with `frames` (negative for back) pauses first, then moves, clamped at frame 0 and the last frame. Reply: `state` `paused` (only if it was playing), `position`, `ok`. After the end, a step back works from the last frame. *(M3.3; transcript `step_by_frames`)*
- The window's `←` `→` step one frame, `Shift+←` `Shift+→` one second of frames (the clip's rate rounded: 24 at 23.976, 30 at 29.97), and `j` / `l` with `k` held step one frame (Resolve's way). Each arrives at the host as the `step` command's events with no `ok`. *(M3.3)*
- A step back inside the last 250 frames or so shown decodes nothing (the frame cache, M3.2); further back is a seek.

## 4c. Shuttle

- `rate` 1, 2, 4 or 8 plays forward at that speed from where the picture is (after the end, from frame 0); 0 pauses; 1 is `play`. Reply: `state` `playing` if it was not, then `position`, whose `rate` names the speed, then `ok`. Already playing, a new rate counts from the frame due now with no `state` event. *(M3.4; transcript `shuttle_forward`)*
- Above 1× frames are skipped so the picture keeps up with the clock, and there is no sound; back at 1×, sound starts again from the picture. At the end, `position` says `rate` 0, then `state` `ended`.
- `rate` −1 or −2 plays backwards at that speed from where the picture is (at frame 0, from the last frame; after the end, from the last frame). No sound backwards. Frames come out of the cache; when it runs out, the group of pictures the frame is in is decoded whole, and the frames that went by meanwhile are skipped (a long GOP shows fewer frames at −2×, PLAN §2). While the cache serves one group, the group before it is decoded ahead when the cache has room for it (72 MB: some ten one-second groups at 320p), so a steady reverse on a proxy never waits at a group's edge (it waited four to five frames at each, once a second, on a real screen; test `backwards_at_a_steady_pace_the_edge_of_a_group_shows_no_wait`). *(24 December 2026)* Into frame 0: `position` with `rate` 0, then `state` `paused` (not `ended`: that is the clip's end); with `loop` on, round to the last frame instead. *(M4.1; transcript `shuttle_back`; PLAN §11, 24 December 2026)*
- The window's `l` plays forward and each further press doubles the speed to 8×; `j` plays backwards, and pressed again goes to −2× and stays; `k` pauses (and held, makes `j` / `l` step). *(M3.4, M4.1)*

## 5. Sound

- Default: every channel, mixed to both sides, at the recorded level, not muted. The host decides what else is heard (PLAN §11, 20 December 2026). *(M2.4)*
- `audio` sets any of `channels` (a list of flat channel numbers), `map` (`mix` or `lr`), `volume` (0 to 2), `mute`; a field left out keeps its value. **The choice is kept from one `open` to the next.** *(M2.4; test `audio_is_kept_from_one_open_to_the_next_and_checked_against_the_clip`)*
- **`channels` is checked against the clip open now:** a number the clip does not have is `bad_value` and nothing changes. With no clip open, any channels may be chosen, for the clip to come. So a host that wants channels for the next clip sends `audio` after `opened`, not before `open`, unless it knows the clips alike. *(M2.4)*
- `mix`: every chosen channel on both sides. `lr`: the chosen channels left, right, left… in **camera order** (by flat number), whatever order the list gives; one chosen channel plays on both sides. Each side's channels share one gain, 1/√n for n of them, so n together are no louder than one. *(M2.4; test `lr_goes_left_right_in_camera_order_whatever_order_is_asked`)*
- Mute is silence while time passes; `Shift+M` in the window does the same as `audio` with `mute` set to the opposite of now. Volume scales the mix; 0 is silent.
- A change of `audio` is heard within about a quarter of a second (the ring to the device holds 200 ms). *(M2.5)*
- Pause stops sound at once (nothing stale plays on resume). *(M2.5; heard on the stick)*
- With more than 16 channels the first 16 are played (section 3).

## 6. The window

- A native Wayland window, app id `magplay`, title "MagPlay", that opens at 640×360 the first time and at its last remembered size after that (below), and can be made as small as 160×90 (logical pixels). Position and staying on top are the compositor's: a host or an admin sets them with a compositor rule on the app id (sway: `for_window [app_id="magplay"] …`). *(M1.7, M1.10; PLAN §11)*
- `window` with `fullscreen` fills the screen or leaves it; `size` (`WxH`, logical pixels) asks the compositor for that inner size. A floating window takes it; a tiled one keeps the compositor's size, with no error, since the window's size is the compositor's then. Below 160×90 is `bad_value` and nothing changes. Both fields together: full screen first. Reply: `ok`. Headless, `window` only answers `ok`. *(M4.3; transcript `window_size`; `tests/view/sway.sh`)*
- The picture keeps its shape at every window size, centred on black. *(M1.8)*
- **The close button does nothing but a log line.** MagPlay ends only on `quit` or when the host closes its standard input; the host is not told of a close request (PLAN §11, 20 December 2026). *(M1.7)*
- The channel meters (one bar a channel, right edge, in decibels) are drawn whenever a clip with audio is open and the overlay is shown, for every channel whether chosen or not, before volume and mute. They are redrawn with each frame shown, and on their own ten times a second while a bar is still falling (not at every vertical blank: that cost ten points of a core on the stick, M3's targets). *(M2.7, M3.6)*
- **A window nobody can see** (minimised, on another workspace) is not drawn, and a playing clip **pauses by itself** after two seconds: `state` `paused` and `position`, with no `ok`, as when a key pauses it. It stays paused when the window is seen again, with its frame on screen at once. MagPlay knows it by the compositor asking for no frames, so a window wholly covered by another one pauses too on the Ubuntu desktop (GNOME), and one partly covered plays on. A host that sends `play` while the window is hidden gets two seconds more. Nothing changes with `--headless`. *(the owner's decision, PLAN §11, 27 December 2026; test `a_playing_clip_pauses_when_the_window_is_not_seen_and_a_resting_one_says_nothing`; `tests/view/sway.sh`)*
- **The overlay** is drawn from the start, over the picture's top-left corner: the frame's timecode (when the clip has one), `frame N / count`, the time as `H:MM:SS.ff`, the speed (`paused`, `1×` to `8×`, `end`), and the title when there is one; the meters are its right edge. Text is white on a translucent dark block, DejaVu Sans Mono at a sixteenth of the window's height (9 px at the smallest window, 32 at a 1080 screen); in a window under 180 px tall only the timecode (the frame when there is none) and the speed are shown (the owner's decision on the stick, PLAN §11, 24 December 2026); with `fonts-dejavu-core` missing the text is left out, with a warning in the log, and the meters stay. `overlay` with `on` false hides it all (meters included), `on` true shows it again; `title` renames the open clip (a title sent with no clip open is dropped: the next `open` brings its own); a title wider than the window is cut where it stops fitting, so a title of any length is safe. Reply: `ok`; nothing else changes, so `position` keeps coming. Hidden or shown is kept from one clip to the next and across `close`. The window's `Shift+O` turns it the other way. *(M3.6; transcript `overlay_on_and_off`; `tests/view/sway.sh`)*

- **The window's size is remembered** in `$XDG_STATE_HOME/magplay/state.txt` (`~/.local/state/magplay/state.txt`; `docs/formats.md`), written as MagPlay ends when the size changed, and asked for when the window next opens. Only a size that is the window's own is kept: under a tiling compositor (sway with the window tiled), which gives the window another size as it opens (within its first two seconds), nothing is remembered that run; full screen and maximized sizes are never remembered. A size the host asks for with `window` `size` and is granted is the window's own whenever it comes, and is remembered (M4's finding 1, 24 December 2026). A host that wants a fixed size sends `window` `size` after `hello` each time and need not care. A broken state file is a warning in the log and the defaults; with no `XDG_STATE_HOME` or `HOME` there is no file and a warning. *(M4.4; PLAN §11, 24 December 2026; `tests/view/sway.sh`)*

## 7. Problems during playback

- When decoding fails in the middle of a clip (a file that ends before its last frame, a broken stream), MagPlay sends `error` with code `decode_failed`, `id` null, and two fields more: `path` (the clip) and `frame` (where playback was). Once per failure. The picture stays on the last good frame; sound stops when its stream ends. The clip stays open; the host decides (Magvault fetches the proxy again, D56). *(M1.11; test `a_decode_failure_mid_clip_goes_to_the_host_once_with_the_clip_and_the_frame`)*
- A broken packet or frame inside a clip is skipped, logged and counted; playback goes on. *(M1.3)*

## 8. Keys

`docs/key-command-parity.md` is the table: `Space` (toggle), `f` (full screen on or off), `Esc` (leaves full screen; otherwise it is the host's), `Shift+M` (mute), `Shift+O` (overlay), `←` `→` and `Shift+←` `Shift+→` (step), `k` held with `j` / `l` (step), `k` (pause), `l` (forward, faster each press), `j` (backwards, then −2×). *(M1.9 to M4.1)*

- **Every other key pressed in the window goes to the host** as `{"event":"key","key":…,"mods":[…]}`: a printable key is the character it made (`"b"`, `"2"`, `"M"`, `"["`), a named key one of `Up` `Down` `Left` `Right` `PageUp` `PageDown` `Home` `End` `Enter` `Esc` `Tab` `Backspace` `Delete` `Insert` `Space` `F1`…`F12` (PLAN §4, crossterm's names). `mods` lists `ctrl` and `alt` when held, and `shift` only with a named key (`Shift+Space` is `Space` with `["shift"]`; `Shift+m` is `"M"` with `[]`, since the character carries it). Keys the protocol has no name for (a modifier alone, media keys) are not sent. Key repeat is not sent: one event per press. The mapping from the window's own key names lives in one module (`magplay-view/src/keynames.rs`). *(M4.2; test `keys_go_the_same_way_as_lines_with_no_ok`; on the stick: Magvault's Logging keys)*
- `keys` with `own` (a list of key names) says which of MagPlay's keys it keeps; every other key, MagPlay's included, goes to the host. Names are without Shift: `"M"` is `Shift+M`, `"Right"` is both `→` and `Shift+→`, `"j"` covers `j` and `k`-held `j`. The default is all of MagPlay's keys (`Space` `Left` `Right` `Esc` `j` `k` `l` `f` `M` `O`); `own: []` gives every key to the host. Reply: `ok`; a name that is not a key is `bad_value`. Headless there is no window, so `keys` only answers `ok`. *(M4.2; transcript `keys_command`)*

## 9. Ending

- `quit`: `ok`, then exit 0. Lines after `quit` are not read.
- The host closing MagPlay's standard input: MagPlay exits 0 after the current command. A host that dies takes MagPlay with it.
- Exit 1: MagPlay could not start (`no_display`, `no_gpu`, a thread that would not start), or a fault inside MagPlay (a panic on any of its threads) ended it: the window closes, the log's last error line says the thread, the place and the message, and the host sees standard output close. Exit 2: an unknown switch. Nothing else exits MagPlay: a bad line, a bad clip or a decode failure is an `error` and it carries on. Every error code of `docs/protocol.md` is in a transcript (`open_errors`, `lines_that_are_not_commands`, `decode_failed_during_playback`, `no_wayland_session`) or in `tests/view/sway.sh` (`no_gpu`), except `no_device`, which needs a machine with no sound device. *(M1.6, M1.7, M4.5)*

## 10. The log

MagPlay logs to standard error and to a daily file under `$XDG_STATE_HOME/magplay/logs/` (`~/.local/state/magplay/logs/`), kept 30 days, in Magvault's format: `<time>  <LEVEL>  <module>  <message>`, the time UTC to the millisecond (`2026-12-24T09:46:49.120Z`), so a test can time the lines. With `--debug`, some lines are a contract a test may read (coding rulebook §9): `frame N on screen` on the draw that presents a frame (at most ten a second while playing; always the first frame after `open` or `seek`, whatever its number, so a test can wait on it; never for a redraw of the same picture), `key … : …` for each key pressed in the window (its command, or the `key` event it becomes), `full screen On|Off`, `surface …` once the window can draw. A test that needs the first frame on screen waits for `frame N on screen`, as `tests/view/sway.sh` does. *(M1.1, M1.7 and after)*

## 11. Headless mode

`--headless`: no window, no sound device, no `no_device`, no state file. `hello` says `gl` and `software: true`. Everything else answers as with a window: `window`, `keys` and `overlay` answer `ok` with nothing to show, playback runs against the monotonic clock, `position` counts frames as it would on a screen, and every error code but `no_display`, `no_gpu` and `no_device` can come. A host's own tests run on any machine, with no Wayland session, and get the same transcript; the contract transcripts in `tests/contract/` are made this way (`tests/contract/check.py` is a runner a host can copy: lines in, events out, `# wait:` for what MagPlay says in its own time). *(M1.6, M2.5, M4.6)*

## 12. What is built, and what is checked where

Every command, event and error code of `magplay/1` is built (M4.6, 24 December 2026); `rate` 0 is `pause` and `rate` 1 is `play`. Hardware checks so far: M1 and M2 on the roaming stick (`docs/tests/`); M3 handed over (`docs/prompts/m3-stick-check.md`); M4's reverse, keys, window size and state file checked headless and on software sway, the stick's turn with M3's.

## 13. A transcript

```
← {"event":"hello","protocol":"magplay/1","version":"0.1.0","backend":"vulkan","software":false}
→ {"cmd":"open","path":"/srv/proxies/A001C003.mp4","frame":250,"id":1}
← {"event":"opened","path":"/srv/proxies/A001C003.mp4","frames":7500,"fps":"25/1","duration_s":300.0,"width":568,"height":320,"timecode":null,"audio":[{"stream":0,"channel":0,"layout_name":"mono"},{"stream":1,"channel":0,"layout_name":"mono"}],"channels_total":2}
← {"event":"state","state":"paused"}
← {"event":"position","frame":250,"seconds":10.0,"tc":null,"rate":0}
← {"event":"ok","id":1}
→ {"cmd":"audio","channels":[0,1],"map":"lr","id":2}
← {"event":"ok","id":2}
→ {"cmd":"play","id":3}
← {"event":"state","state":"playing"}
← {"event":"position","frame":250,"seconds":10.0,"tc":null,"rate":1}
← {"event":"ok","id":3}
← {"event":"position","frame":253,"seconds":10.12,"tc":null,"rate":1}
…
→ {"cmd":"quit","id":9}
← {"event":"ok","id":9}
```

The exact fields and numbers of each event are in `tests/contract/*.ref`, which the suite holds MagPlay to.
