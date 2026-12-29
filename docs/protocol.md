# The protocol `magplay/1`

For the authors of host programs. This is the contract MagPlay keeps with them: what goes in on standard input, what comes out on standard output, and what each means. It was PLAN §4 until M5.4 (24 December 2026); PLAN §4 now points here. Within `magplay/1` nothing is removed and nothing changes meaning; additions are allowed, and a host ignores fields it does not know. Removing or changing anything is `magplay/2`, the owner's decision.

What MagPlay *does* with each command, step by step, with the test that checks it, is `docs/host-guide.md`. The examples below are taken word for word from the contract transcripts in `tests/contract/` (testing guidelines §7): `tests/protocol-doc.sh` checks that every line here is a line there, so the examples cannot drift from what MagPlay answers. In them `→` is a line the host writes and `←` a line MagPlay writes; `@FIXTURES@` stands for the test clips' folder, and `<version>`, `<backend>`, `<bool>` and `<message>` for what varies by machine or by wording.

## 1. The conversation

JSON Lines: one object per line, UTF-8, newline-terminated. The host writes commands to MagPlay's standard input; MagPlay writes events to its standard output, and only events: the log goes to standard error and to its own files. A command may carry an `id` (a number or a string); the reply event, `ok` or `error`, carries the same `id`. A command without an `id` gets no reply. Commands are answered in the order sent, one at a time; between replies MagPlay writes events of its own (`position`, `state`, `key`, `decode_failed`).

The first line MagPlay writes is `hello`, once. It ends on `quit`, or when the host closes standard input or stops reading standard output; then it exits 0.

```transcript hello_then_quit
← {"event": "hello", "protocol": "magplay/1", "version": "<version>", "backend": "<backend>", "software": "<bool>"}
→ {"cmd":"quit","id":1}
← {"event": "ok", "id": 1}
```

A line that is not UTF-8, not JSON, not an object or not a known command gets `error` `bad_command`, with the line's `id` when one could be read. A known command with a field that will not do gets `bad_value`. A field MagPlay does not know, in a command it does, is passed over (section 7). MagPlay never exits over a bad line.

```transcript lines_that_are_not_commands
→ not json
← {"event": "error", "id": null, "code": "bad_command", "message": "<message>"}
→ {"cmd":"dance","id":5}
← {"event": "error", "id": 5, "code": "bad_command", "message": "<message>"}
→ {"cmd":"play","id":6,"a_field_from_a_later_version":true}
← {"event": "error", "id": 6, "code": "bad_value", "message": "<message>"}
```

(That last `play` is `bad_value` because no clip is open, not because of the extra field.)

## 2. Commands

| Command | Fields | Does |
|---|---|---|
| `open` | `path`; optional `title`, `start_tc` (`HH:MM:SS:FF`, `;` for drop-frame), `frame` (start there), `play` (bool) | Opens a clip, replacing the current one |
| `play`, `pause`, `toggle` | | |
| `seek` | `frame`, or `seconds`, or `tc` | Goes there and shows that frame (paused or playing as before) |
| `step` | `frames` (±N) | Steps, pausing first |
| `rate` | `value`: −2, −1, 0, 1, 2, 4, 8 | Shuttle speed (0 = pause) |
| `loop` | `on` (bool) | Loops the clip |
| `audio` | optional `channels` (list of flat channel numbers heard), `map` (`"mix"`, or `"lr"`: the chosen channels left, right, left… in camera order, PLAN §11), `volume` (0–2), `mute` (bool) | Sound choices |
| `overlay` | `on` (bool); optional `title` | Shows or hides the overlay; renames the clip |
| `keys` | `own` (list of keys MagPlay handles itself; the rest go to the host) | |
| `window` | optional `fullscreen` (bool), `size` (`WxH`, in the window's logical pixels) | Position and staying on top are the desktop's (PLAN §2, item 8) |
| `close` | | Closes the clip, keeps the window |
| `quit` | | Exits |

### `open`

Reply: `opened`, then `state` (`paused`, or `playing` with `play: true`), then `position`, then `ok`. The sound choices (`audio`) are kept from one clip to the next.

```transcript open_a_clip_paused
→ {"cmd":"open","path":"@FIXTURES@/2397-g1.mp4","id":1}
← {"event": "opened", "path": "@FIXTURES@/2397-g1.mp4", "frames": 144, "fps": "24000/1001", "duration_s": 6.006, "width": 568, "height": 320, "timecode": "01:00:00:00", "audio": [{"stream": 0, "channel": 0, "layout_name": "stereo"}, {"stream": 0, "channel": 1, "layout_name": "stereo"}], "channels_total": 2}
← {"event": "state", "state": "paused"}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "01:00:00:00", "rate": 0}
← {"event": "ok", "id": 1}
→ {"cmd":"close","id":2}
← {"event": "closed"}
← {"event": "ok", "id": 2}
```

A `frame` past the end is clamped to the last frame, and `position` shows the clamp:

```transcript open_at_a_frame_and_past_the_end
→ {"cmd":"open","path":"@FIXTURES@/25-g1.mp4","frame":100000,"id":2}
← {"event": "opened", "path": "@FIXTURES@/25-g1.mp4", "frames": 150, "fps": "25/1", "duration_s": 6.0, "width": 568, "height": 320, "timecode": "10:00:00:00", "audio": [{"stream": 0, "channel": 0, "layout_name": "stereo"}, {"stream": 0, "channel": 1, "layout_name": "stereo"}], "channels_total": 2}
← {"event": "state", "state": "paused"}
← {"event": "position", "frame": 149, "seconds": 5.96, "tc": "10:00:05:24", "rate": 0}
← {"event": "ok", "id": 2}
```

A clip that cannot be opened is an `error` and the clip before stays open: `not_found`, `unreadable` (a folder, or a file that is not media), `no_video` (sound alone):

```transcript open_errors
→ {"cmd":"open","path":"/no/such/clip.mp4","id":1}
← {"event": "error", "id": 1, "code": "not_found", "message": "<message>"}
→ {"cmd":"open","path":"@FIXTURES@/broken-not-media.mp4","id":3}
← {"event": "error", "id": 3, "code": "unreadable", "message": "<message>"}
→ {"cmd":"open","path":"@FIXTURES@/broken-no-video.mp4","id":4}
← {"event": "error", "id": 4, "code": "no_video", "message": "<message>"}
```

### `play`, `pause`, `toggle`, `rate`

`rate` 1 is `play`, `rate` 0 is `pause`; 2, 4 and 8 play forward faster, −1 and −2 backwards. Reply: `state` `playing` if it was not, `position` (whose `rate` names the speed), `ok`. A change of speed while playing gives no `state`; a command that changes nothing (`play` while playing, `pause` while paused) answers `ok` alone. After the end, forward play starts from frame 0; backwards from the last frame.

```transcript play_pause_toggle
→ {"cmd":"toggle","id":2}
← {"event": "state", "state": "playing"}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 1}
← {"event": "ok", "id": 2}
→ {"cmd":"toggle","id":3}
← {"event": "state", "state": "paused"}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 0}
← {"event": "ok", "id": 3}
→ {"cmd":"pause","id":7}
← {"event": "ok", "id": 7}
```

```transcript shuttle_forward
→ {"cmd":"rate","value":4,"id":2}
← {"event": "state", "state": "playing"}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 4}
← {"event": "ok", "id": 2}
→ {"cmd":"rate","value":8,"id":3}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 8}
← {"event": "ok", "id": 3}
→ {"cmd":"rate","value":0,"id":5}
← {"event": "state", "state": "paused"}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 0}
← {"event": "ok", "id": 5}
→ {"cmd":"rate","value":3,"id":6}
← {"event": "error", "id": 6, "code": "bad_value", "message": "<message>"}
```

```transcript shuttle_back
→ {"cmd":"rate","value":-1,"id":2}
← {"event": "state", "state": "playing"}
← {"event": "position", "frame": 40, "seconds": 1.6, "tc": "10:00:01:15", "rate": -1}
← {"event": "ok", "id": 2}
```

While playing, `position` comes at most ten times a second; at the last frame `position` (with `rate` 0) and then `state` `ended`. Playing backwards into frame 0 gives `position` and `state` `paused`.

### `seek`

Exactly one of `frame`, `seconds` or `tc`. Reply: `position`, then `ok`. Paused stays paused; playing goes on from there. Past the end: the last frame.

```transcript seek_by_frame_and_seconds
→ {"cmd":"seek","frame":40,"id":2}
← {"event": "position", "frame": 40, "seconds": 1.6, "tc": "10:00:01:15", "rate": 0}
← {"event": "ok", "id": 2}
→ {"cmd":"seek","seconds":2.0,"id":3}
← {"event": "position", "frame": 50, "seconds": 2.0, "tc": "10:00:02:00", "rate": 0}
← {"event": "ok", "id": 3}
→ {"cmd":"seek","frame":1,"seconds":1,"id":6}
← {"event": "error", "id": 6, "code": "bad_value", "message": "<message>"}
```

By `tc`, in the clip's own timecode, written as `position` shows it (`;` before the frames on a drop-frame clip). A dropped label, the wrong mark, or a clip with no timecode is `bad_value`.

```transcript seek_by_timecode
→ {"cmd":"seek","tc":"00:09:00;02","id":2}
← {"event": "position", "frame": 60, "seconds": 2.002, "tc": "00:09:00;02", "rate": 0}
← {"event": "ok", "id": 2}
→ {"cmd":"seek","tc":"00:09:00;00","id":3}
← {"event": "error", "id": 3, "code": "bad_value", "message": "<message>"}
```

### `step`

`frames`, negative for back. Pauses first, then moves, clamped at frame 0 and the last frame. Reply: `state` `paused` (only if it was playing), `position`, `ok`.

```transcript step_by_frames
→ {"cmd":"step","frames":-5,"id":3}
← {"event": "position", "frame": 6, "seconds": 0.24, "tc": "10:00:00:06", "rate": 0}
← {"event": "ok", "id": 3}
→ {"cmd":"step","frames":-100,"id":4}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 0}
← {"event": "ok", "id": 4}
→ {"cmd":"step","frames":-1,"id":7}
← {"event": "state", "state": "paused"}
← {"event": "position", "frame": 0, "seconds": 0.0, "tc": "10:00:00:00", "rate": 0}
← {"event": "ok", "id": 7}
```

### `loop`

A setting kept from one clip to the next: on, the frame after the last is frame 0 (backwards, the frame before 0 is the last), with no `state` event. Reply: `ok`.

```transcript loop_is_a_setting
→ {"cmd":"loop","on":true,"id":1}
← {"event": "ok", "id": 1}
→ {"cmd":"loop","on":"yes","id":3}
← {"event": "error", "id": 3, "code": "bad_value", "message": "<message>"}
```

### `audio`

Each field left out is left as it is. `channels` are flat channel numbers from `opened`'s `audio` list; a channel the open clip does not have is `bad_value` (with no clip open any may be chosen, for the clip to come). `map` is `mix` (every chosen channel on both sides) or `lr` (the chosen channels left, right, left… in camera order; one channel on both sides). `volume` 0 to 2. Reply: `ok`.

```transcript audio_choices
→ {"cmd":"audio","channels":[0,1],"map":"lr","id":3}
← {"event": "ok", "id": 3}
→ {"cmd":"audio","volume":0.5,"mute":true,"id":4}
← {"event": "ok", "id": 4}
→ {"cmd":"audio","channels":[4],"id":6}
← {"event": "error", "id": 6, "code": "bad_value", "message": "<message>"}
→ {"cmd":"audio","volume":3,"id":7}
← {"event": "error", "id": 7, "code": "bad_value", "message": "<message>"}
```

### `overlay`

`on` shows or hides it (meters included); `title` renames the open clip. Kept from one clip to the next. Reply: `ok`.

```transcript overlay_on_and_off
→ {"cmd":"overlay","on":true,"title":"Renamed","id":3}
← {"event": "ok", "id": 3}
→ {"cmd":"overlay","on":"yes","id":4}
← {"event": "error", "id": 4, "code": "bad_value", "message": "<message>"}
```

### `keys`

`own` lists the keys MagPlay keeps for itself, named without Shift (`M` is `Shift+M`, `Right` is both arrows); every other key goes to the host as a `key` event. The default is all of MagPlay's keys: `Space` `Left` `Right` `Esc` `j` `k` `l` `f` `M` `O`. Reply: `ok`; a name that is not a key is `bad_value`.

```transcript keys_command
→ {"cmd":"keys","own":["Space","f","Right","Left"],"id":1}
← {"event": "ok", "id": 1}
→ {"cmd":"keys","own":["NoSuchKey"],"id":3}
← {"event": "error", "id": 3, "code": "bad_value", "message": "<message>"}
```

### `window`

`fullscreen` fills the screen or leaves it; `size` asks the compositor for that inner size (a tiling compositor keeps its own, with no error). Below 160×90 is `bad_value`. Reply: `ok`.

```transcript window_size
→ {"cmd":"window","size":"800x450","id":1}
← {"event": "ok", "id": 1}
→ {"cmd":"window","size":"100x50","id":3}
← {"event": "error", "id": 3, "code": "bad_value", "message": "<message>"}
```

### `close` and `quit`

`close` gives `closed`, then `ok`; the window stays. `quit` gives `ok` and MagPlay exits 0. Commands after `close` that need a clip are `bad_value`.

```transcript step_by_frames
→ {"cmd":"close","id":8}
← {"event": "closed"}
← {"event": "ok", "id": 8}
→ {"cmd":"step","frames":1,"id":9}
← {"event": "error", "id": 9, "code": "bad_value", "message": "<message>"}
```

## 3. Events

| Event | Fields | When |
|---|---|---|
| `hello` | `protocol` (`magplay/1`), `version`, `backend` (`vulkan` / `gl`), `software` (bool: true when the picture is drawn by the CPU, not a GPU) | First line, once |
| `ok` / `error` | `id`; `error` also has `code` and `message`; `decode_failed` during playback also has `path` and `frame` (where playback was) | Reply to a command with an `id`; `error` also for problems without one (`id` null) |
| `opened` | `path`, `frames`, `fps` (rational string), `duration_s`, `width`, `height`, `timecode` (start, or null), `audio`: a list of `{stream, channel, layout_name}`, at most 16; `channels_total`: every channel in the file, more than the list when over 16 | After `open` succeeds |
| `position` | `frame`, `seconds`, `tc` (or null), `rate` | On every change while paused, and at most 10 times a second while playing |
| `state` | `state`: `playing` / `paused` / `ended` | On change, whether by a command, a key, the end, or the window being hidden (a playing clip then pauses) |
| `key` | `key`: MagPlay's own name (below), `mods`: a list of `"shift"`, `"ctrl"`, `"alt"` | A key pressed in the window that MagPlay does not handle |
| `closed` | | After `close` |

A decode failure during playback is an `error` with `id` null, `code` `decode_failed`, the clip's `path` and the `frame` playback was at; the picture stays on the last good frame and MagPlay carries on. Here the clip's file ends before its last frame, and a step onto a frame it lacks finds that out:

```transcript decode_failed_during_playback
→ {"cmd":"step","frames":5,"id":2}
← {"event": "position", "frame": 90, "seconds": 3.6, "tc": "10:00:03:15", "rate": 0}
← {"event": "ok", "id": 2}
← {"event": "error", "id": null, "code": "decode_failed", "message": "<message>", "path": "@FIXTURES@/broken-cut.mp4", "frame": 90}
```

Key names (decided 18 December 2026 with Magvault, its Q8; they map one-to-one onto crossterm's): a printable key is the character it produces (`"m"`, `"M"`, `"2"`, `"["`); a named key is `"Up"`, `"Down"`, `"Left"`, `"Right"`, `"PageUp"`, `"PageDown"`, `"Home"`, `"End"`, `"Enter"`, `"Esc"`, `"Tab"`, `"Backspace"`, `"Delete"`, `"Insert"`, `"Space"`, `"F1"`…`"F12"`. For a printable character, `"shift"` is in `mods` only when Shift changes nothing visible: `"M"` comes with `mods: []`, `Shift+Space` with `["shift"]`. MagPlay maps `winit`'s keys to these names in one place, so a `winit` upgrade cannot change them. A key event looks like `{"event":"key","key":"b","mods":[]}`; keys come only from a window, so no transcript (which runs headless) holds one.

## 4. Error codes

Stable: `not_found`, `unreadable`, `no_video`, `decode_failed`, `bad_command`, `bad_value`, `no_device` (no audio device: plays silent), `no_gpu` (no usable backend: exits), `no_display` (no Wayland session to open a window in: exits). A host matches on `code`, never on `message`, which is for people and may change.

`no_display` and `no_gpu` come instead of `hello`, once, with `id` null, and MagPlay exits 1:

```transcript no_wayland_session
← {"event": "error", "id": null, "code": "no_display", "message": "<message>"}
```

`no_device` comes once after `hello`, with `id` null, when there is no sound device; MagPlay plays silent. Never in headless mode.

## 5. Exit codes

Stable: **0** after `quit`, or when the host closes its side (standard input, or it stops reading standard output); **1** when MagPlay cannot start (`no_display`, `no_gpu`, a thread that will not start), said as one `error` with `id` null before it exits, with no `hello`, and when a fault inside MagPlay (a panic on any of its threads) ends it after `hello`, said in the log alone; **2** for a switch it does not know, said in the log alone. Nothing else exits MagPlay: a bad line, a bad clip or a decode failure is an `error` and it carries on.

## 6. Switches

`--headless`: no window, no sound device, no `no_device`; the same events on every machine, for a host's own tests. `--debug`: debug lines in the log. `magplay(1)` (`share/magplay.1`) has the rest.

## 7. Fields MagPlay does not know, and how the protocol grows

`magplay/1` only grows: a command, an event, a field or an error code may be added; nothing is removed, renamed, or changes its meaning or type (coding rulebook §15). The owner decided on 24 December 2026 how a MagPlay meets what it does not know, and this section is that rule in full.

**The rule.** In a command MagPlay knows, a field it does not know is passed over: no error, no log line, no change to what the command does. That holds whatever the field's name, type or depth: a string, a number, `null`, a list, an object with objects in it; a known field's name in another case (`Frame` beside `frame`); a field that belongs to another command (`frames` in a `seek`); a field inside a nested object such as `audio`'s. A command made only of fields MagPlay does not know is that command with nothing asked: `audio` with `fade` alone answers `ok` and changes nothing.

**What it does not do.** An unknown field rescues nothing and excuses nothing. A command that is missing a field it needs is `bad_value` however many other fields it carries (`step` with `frame` instead of `frames`). A known field of the wrong type or outside its range is `bad_value` whatever else is in the line. An unknown *command* is `bad_command`, never passed over: a host that sends `rewind` to a MagPlay that lacks it is told at once.

```transcript unknown_fields
→ {"cmd":"open","path":"@FIXTURES@/mono4.mp4","frame":10,"from_a_later_version":{"deep":[1,{"x":null}]},"Frame":99,"id":1}
← {"event": "position", "frame": 10, "seconds": 0.4, "tc": null, "rate": 0}
← {"event": "ok", "id": 1}
→ {"cmd":"audio","fade":"in","id":2}
← {"event": "ok", "id": 2}
→ {"cmd":"seek","frame":20,"frames":30,"id":4}
← {"event": "position", "frame": 20, "seconds": 0.8, "tc": null, "rate": 0}
→ {"cmd":"step","frame":1,"id":5}
← {"event": "error", "id": 5, "code": "bad_value", "message": "<message>"}
→ {"cmd":"dance","frames":1,"id":7}
← {"event": "error", "id": 7, "code": "bad_command", "message": "<message>"}
```

**Why.** Magvault and MagPlay are two packages that are not always upgraded together. When a field is added to `magplay/1` (as `channels_total` and `decode_failed`'s `path` and `frame` were), a newer host sends it to every MagPlay it meets. An older MagPlay that refused the line would stop playing at the first new field; one that passes it over plays on as it did, and the host gets the old behaviour, which is a behaviour it already knows. The price is that a host author's typo (`"frame"` for `"frames"` where both are optional, `"mix"` for `"map"`) is not told. The owner weighed the two and chose playing on.

**For the host author.** Three ways to be sure a field reached MagPlay:
- *Check the version first.* `hello` carries `protocol` and `version`. Every addition to `magplay/1` is listed in this document with the MagPlay version that brought it (the `(M…)` marks and `docs/host-guide.md`'s dates); a host that needs a field sends it only to a version that has it, or reads the old behaviour as the answer.
- *Check the effect.* A field that did something shows in the events: `opened` after an `open` with `frame` reports that frame in `position`; `audio` with `volume` is heard; `window` with `size` resizes. A field whose effect is missing was passed over, or is not in this version.
- *Run a transcript.* `magplay --headless` answers the same lines on every machine (section 6); a host's own test suite can hold its lines with their expected events, as `tests/contract/` does here, and a typo shows as a missing event. Nothing about the field's name is checked otherwise: MagPlay does not warn, so that a newer host does not fill an older MagPlay's log with lines about fields that are right.

**The mirror rule for hosts.** MagPlay may add a field to any event, and may add events, within `magplay/1`. A host passes over a field it does not know in an event it does, and an event it does not know altogether, never refusing a line for them. A host that matches events by their full shape breaks at the next addition; one that reads the fields it needs by name does not.

**What would be `magplay/2`.** Refusing unknown fields; removing or renaming a field; a field that means something else or changes type; an event or error code that goes away. None of that happens in `magplay/1`, and `magplay/2` is the owner's decision.
