# Questions for the Magvault team

**Open: Q20** (19 December 2026, section E: the fourth channel of 6- and 8-channel audio).

**Q1 to Q19 answered** on 18 December 2026 in Magvault's `docs/magplay-answers.md` (`122d4e8`). The answers are recorded in `PLAN.md` §11; the ones left to the owner are in `PLAN.md` §10.

From the MagPlay side, 18 December 2026. MagPlay is the player Magvault's Logging screen will drive (MagPlay `PLAN.md`; protocol `magplay/1` in its §4). These are the things MagPlay cannot decide alone. Each says why it matters, what MagPlay will do if nothing changes, and which build step waits on it (`docs/build-plan.md`).

Answers go into MagPlay's `PLAN.md` §11 with their date. A question that turns out to be the owner's goes to PLAN §10.

## A. The proxies MagPlay plays

**Q1. What exactly is in a 320p proxy, and in an HQ proxy?**
Video codec and profile, pixel format (`yuv420p`?), colour tags (BT.709? limited range?), the keyframe interval (exactly one second, or one second rounded to frames?), how interlaced sources are made progressive (50i to 25p, or 50p?), the audio codec, and how channels are kept (one stream per camera track, or several channels in one stream, and with which layout names). A real `ffprobe -show_streams` of one of each would answer it.
*Why:* the test clips should match what loggers will really play, and the colour conversion needs the tags to be right.
*Default:* fixtures as PLAN §5; colours from the tags, BT.601 when there are none.
*Blocks:* M0.5 (fixtures), M1.8 (colour).

**Q2. Do the proxies carry a timecode tag, and which timecode is right?**
MagPlay uses the file's timecode tag first, then the `start_tc` Magvault sends, then none (PLAN §2). Does the proxy keep the camera's timecode? If Magvault's database and the file disagree, which should win? Is drop-frame marked (`;`) in what Magvault sends?
*Why:* loggers read the timecode on screen; it must match Magvault's.
*Default:* the file's tag wins.
*Blocks:* M3.5.

**Q3. Is the file complete and its path plain when `open` is sent?**
Will Magvault only send `open` once a fetched proxy is fully in the local cache? Can a path contain bytes that are not UTF-8? (The protocol is JSON, which carries UTF-8 only.)
*Why:* a half-fetched file looks broken (`unreadable`), and a non-UTF-8 path cannot be sent at all.
*Default:* `open` only for complete files; paths are UTF-8.
*Blocks:* nothing yet; M1.2 tests it.

## B. Where MagPlay runs, and its window

**Q4. Which machines will log with MagPlay, and how do loggers reach them?**
Is the Logging screen always run on a machine with a desktop in front of the logger (not over SSH)? Which GPUs do those machines have? Is dora like them?
*Why:* MagPlay needs a desktop session and a GPU (Vulkan, or GL as the fallback). Over SSH with no display it can only report `no_gpu`.
*Default:* local desktop sessions on Ubuntu 26.04; dora stands in for them.
*Blocks:* the hardware tests from M1.

**Q5. Where should the player window be, next to the terminal?**
Ubuntu 26.04's desktop runs on Wayland only. On Wayland a program cannot place its own window or find where it is; only the desktop can. MagPlay can remember and set its **size**, but not its **position**, unless it runs through XWayland.
*Why:* PLAN §2 asks for size and position remembered, and `window` has a `geometry` with a position.
*Default (proposed to the owner):* native Wayland; size remembered; position left to the desktop; the logger places the window once per session.
*Blocks:* M4.3, M4.4.

**Q6. Does the player need to stay on top of the terminal?**
On Wayland a program cannot make itself always-on-top; the logger can, from the window's menu (`Alt+Space`).
*Why:* `window` has `on_top`.
*Default:* `on_top` does nothing on Wayland and says so in the log.
*Blocks:* M4.3.

**Q7. Would you rather MagPlay ran through XWayland, to get position and on-top back?**
The cost: XWayland windows can look soft on scaled (HiDPI) screens, and it is the older path. The spike (S0.4) will show what works on dora before anything is decided.
*Why:* it trades picture quality for window control.
*Default:* native Wayland, as Q5.
*Blocks:* M4.3.

## C. Keys

**Q8. How should key names look in the `key` events MagPlay sends you?**
PLAN §4 says "as `winit` names it", but `winit` can rename keys between versions, which would silently break the protocol. MagPlay should name keys itself. Proposed: plain names close to what Magvault already uses through crossterm: `"m"`, `"M"`, `"2"`, `"Up"`, `"Down"`, `"PageUp"`, `"Enter"`, `"Esc"`, `"Tab"`, `"F1"`, with `mods` as a list of `"shift"`, `"ctrl"`, `"alt"`. Does that suit Magvault?
*Why:* this becomes part of the `magplay/1` contract and cannot change afterwards.
*Default:* the names above.
*Blocks:* M4.2.

**Q9. When do you need keys to work from the player's window?**
The plan builds key forwarding in M4. It does not depend on sound or seeking, so it can move to just after M1 if the Logging screen needs it sooner.
*Blocks:* the order of M4.2.

**Q10. Is the Logging key list final, and does any planned key clash?**
MagPlay's own keys (`docs/key-command-parity.md`) were checked against Magvault at `d0af7dc`: `Space`, `j` `k` `l`, `←` `→`, `Shift+←` `Shift+→`, `f`, `Esc` (only while full screen), `Shift+M`, `o`. Mute moved to `Shift+M` because `m` is your slow-motion key. Will Phase 8 add Logging keys (PLAN §8 mentions `b` for B-roll and `2` for Wide)? Does any planned key need one of MagPlay's?
*Default:* every other key goes to Magvault; Magvault can turn any MagPlay key off with `keys`.
*Blocks:* M4.2.

## D. What Magvault does with the player

**Q11. Who chooses which audio channels are heard?**
Does Magvault keep a choice per clip or per mag (for example, "this camera's channel 3 is the boom"), and send it with each `open`? Or does the logger choose each time?
*Default:* all channels mixed to both sides, until the host says otherwise; the choice is kept from one `open` to the next.
*Blocks:* M2.4.

**Q12. What does Magvault need from `position`?**
Only to show where the logger is, or will Magvault store a frame or timecode (a moment in a clip)? Is 10 events a second while playing enough?
*Default:* 10 a second; every change while paused.
*Blocks:* nothing; it may add fields later (additions are allowed).

**Q13. What should happen when the selection moves to the next clip?**
Open paused at frame 0, or start playing? Keep the speed and the sound choice?
*Default:* open paused at frame 0 unless `open` says `play`; keep the sound choice; speed back to pause.
*Blocks:* M1.5.

## E. Tests, packaging and logs

**Q14. What do Magvault's tests need from MagPlay, and when?**
Magvault's test machines run its tests in tmux with no display. MagPlay will have a headless mode (no window, no sound, the same events). When do your tests need it, and what will they check?
*Default:* headless mode in M4 (M4.6), built on the test switch MagPlay uses from M1.
*Blocks:* the order of M4.6, and M4.7.

**Q15. Should the `magplay` package be a hard dependency of Magvault?**
A Magvault server with no desktop does not need a player. `Depends`, or `Recommends`? And what should Logging do when MagPlay is missing, or exits with `no_gpu`: log without a player?
*Default:* `Recommends`; Logging works without a player and says why.
*Blocks:* M5.1.

**Q16. Which PPA, and which version scheme?**
The same PPA as Magvault? Who uploads and signs? Version numbers in step with Magvault, or MagPlay's own (`1.0.0` at M5)?
*Default:* the same PPA; MagPlay's own versions.
*Blocks:* M5.2.

**Q17. Will Magvault keep MagPlay's standard error in its log?**
MagPlay writes its log to standard error and to its own daily files (same line format as Magvault's). If Magvault also copies standard error into its log (module `magplay`?), lines appear twice, which may be fine.
*Default:* both; Magvault decides whether to copy.
*Blocks:* nothing.

**Q18. Can you give us a few real proxies for testing on dora?**
Two or three 320p proxies and one HQ proxy, from material that may be shown in test reports (no real people's names in the titles). They stay out of git.
*Blocks:* the M1 hardware test.

**Q20. The fourth channel of 6- and 8-channel audio is lost in the proxies.** (Found 19 December 2026, building the fixtures.)
FFmpeg encodes a stream of 6 or 8 channels to AAC as 5.1 or 7.1. The fourth channel is then the low-frequency one, and AAC keeps only its lowest 280 Hz or so. Tried with the 320p profile's audio settings (`-c:a aac -b:a 128k`, FFmpeg 8.0.1) on files with a 1 kHz tone on every channel: channel 4 came out about 48 dB quieter than the others, with 6 channels and with 8. Speech recorded on channel 4 of such a stream cannot be understood in the proxy. Sources with one mono stream per channel, and streams of 1, 2 or 4 channels, are not affected. The originals are not touched, only the proxies.
MagPlay cannot repair this: the sound is not in the file. Will Magvault encode such streams another way (for example, as one mono stream per channel)?
*Default:* MagPlay plays what the proxy holds.
*Blocks:* nothing on MagPlay's side.

## F. Magvault's own docs

**Q19. Will Magvault's plan be brought up to date?**
Magvault's PLAN D35 still lists "does Logging need a player" as open, and its playback section and Logging mockup describe mpv and 5-second arrow seeks. The owner decided on 18 December 2026 that Logging uses MagPlay. When does Phase 8 need M1?
*Blocks:* nothing on MagPlay's side; it helps both teams read the same plan.
