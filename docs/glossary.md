# MagPlay Glossary

Definitions of the terms used in `PLAN.md`, the code and the docs. `PLAN.md` stays the source of truth for behaviour. Magvault's terms (mag, proxy, logging) are as in its `docs/glossary.md`.

## Programs and roles

**Host**  
The program that starts MagPlay as a child, sends it commands on standard input and reads its events on standard output. The first host is Magvault's Logging screen. A Rust host may instead embed `magplay-core` and `magplay-view`.

**Command / event**  
A line from the host to MagPlay is a command (`open`, `seek`, …). A line from MagPlay to the host is an event (`hello`, `position`, …). Both are one JSON object per line (PLAN §4).

**Protocol `magplay/1`**  
The set of commands, events, fields and error codes in PLAN §4. It only grows: within `magplay/1` nothing is removed or changes meaning.

**Error code**  
The stable `code` of an `error` event (`not_found`, `bad_value`, …). Hosts match on it, never on the message.

**Headless**  
`magplay-core` running with no window and no sound device, as the tests run it.

**Log**  
MagPlay's log lines, on standard error and in daily files under `$XDG_STATE_HOME/magplay/logs/`, in Magvault's line format.

## Media

**Clip**  
One media file MagPlay plays. MagPlay plays one clip at a time.

**Proxy**  
A smaller copy of camera media made by Magvault for browsing: the **320p proxy** (H.264 in MP4) and the optional **HQ proxy** (H.264 or HEVC, as chosen for the project; Magvault's example profile is 8-bit HEVC, and 10-bit HEVC is possible). Proxies keep the source's exact frame rate and every audio channel; since Magvault's D54, each channel as its own mono stream.

**Stream**  
One video or audio track inside a clip. Cameras often record several mono audio streams.

**Frame rate**  
Frames per second as a rational number, `30000/1001` for 29.97. Never a decimal inside MagPlay.

**Time base**  
The unit a stream counts its time in, a rational such as `1/90000`.

**PTS (presentation time stamp)**  
The time a frame or a block of samples is meant to be shown or heard, in its stream's time base. MagPlay identifies frames by it.

**Frame number**  
A frame's place in the clip, counting from 0 at the first video frame. Worked out from its PTS, never by counting packets.

**Keyframe**  
A frame that decodes on its own. Decoding can start only at a keyframe.

**GOP (group of pictures)**  
A keyframe and the frames after it up to the next keyframe. Magvault's proxies will have a GOP of one second, rounded up to whole frames. A long GOP makes seeking and stepping back slower.

## Time and timecode

**Timecode**  
`HH:MM:SS:FF`: the time of day or the camera's count, as hours, minutes, seconds and frames. It comes from the file's timecode tag, else the host's `start_tc`, else there is none. Magvault sends no `start_tc`, so for its proxies it is the file's tag or nothing.

**Drop-frame timecode**  
Timecode for 29.97 and 59.94 that skips frame labels `00` and `01` (`00`–`03` at 59.94) at the start of every minute except every tenth, so the timecode keeps up with the clock. Written with `;` before the frames: `10:04:12;05`.

**`start_tc`**  
The timecode of frame 0, given by the host in `open` when the file has none.

## Playback

**Seek**  
Go to a frame (or a time, or a timecode) and show it.

**Step**  
Move by a number of frames, pausing first.

**Shuttle / rate**  
Playback speed and direction: `-2`, `-1`, `0` (pause), `1`, `2`, `4`, `8`. Set with the `j` `k` `l` keys or the `rate` command. Sound plays at `1` only.

**Master clock**  
The clock that decides which frame is due. While sound plays at `1` it is the **audio clock** (how far the sound device has played). Muted, or at another rate, it is a monotonic clock.

**Frame cache**  
Decoded frames kept around the current position, bounded by bytes, so stepping back and reverse play are instant.

**Underrun**  
The sound device asked for samples that were not ready. MagPlay plays silence for that moment and counts it.

## Sound

**Flat channel number**  
Every channel of every audio stream numbered in one list: stream 0 channel 0 is 0, stream 0 channel 1 is 1, then stream 1, and so on. The `audio` command chooses channels by these numbers.

**Channel map**  
How the chosen channels reach the speakers: `mix` (all mixed to both sides at equal level, the default) or `lr`: the chosen channels left, right, left… in camera order, one channel alone on both sides (PLAN §4, §11). Each side's channels share one gain, 1/√n for n of them, so n channels together are no louder than one.

**Meter**  
The level of one channel, shown in the overlay.

## Window

**Overlay**  
Text and meters drawn over the picture: timecode, frame number and count, time, speed, the title and the channel meters. `Shift+O` or the `overlay` command turns it off.

**Letterbox**  
Black bars that keep the picture in its aspect ratio when the window's shape differs.

**Compositor**  
The Wayland program that draws the desktop and places windows: GNOME's on Ubuntu Desktop, sway on Magvault's Ubuntu Server logging stations. Hosts and compositors find MagPlay's window by its app id, `magplay`.

**Backend**  
How `wgpu` reaches the GPU: `vulkan`, or `gl` as the fallback. Reported in `hello`.

## Testing

**Fixture**  
A short test clip made by `fixtures/make.sh`, never committed. It carries its frame number (as text and as a block code), one tone per audio channel, and a flash with a beep every second.

**Short set**  
The few fixtures the fast suite uses.

**Transcript**  
The lines a test host sends to MagPlay and the lines MagPlay must answer (`tests/contract/`).

**Compliance measure**  
`tests/compliance.sh`: counts the coding-rulebook breaches that can be counted. For MagPlay every count is zero and stays there.
