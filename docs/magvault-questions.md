# Questions for the Magvault team

**20 December 2026, answered:** section H answered by Magvault at `7b5137f` (their `docs/magplay-answers.md` section H, PLAN D56); recorded in `PLAN.md` §11.

**20 December 2026, later:** section H asks Magvault to check six points (D54 as we read it, `lr`, the close button, what M1 built, mid-clip decode failures, the About page).

**20 December 2026:** Magvault's owner decided Q20 as their PLAN D54 (`a3afcd5`): every channel of every stream as its own mono AAC stream, stereo included; recorded in `PLAN.md` §11. Q21 is MagPlay's (decided 19 December). Q22 still waits for the owner to choose an adviser.

**Q20 to Q22 answered** on 19 December 2026 in Magvault's `docs/magplay-answers.md`, section G (`fde50d2`). The owner decided Q20 and Q21 the same day (`PLAN.md` §11): option B for every job with one re-encode of every 320p proxy in Phase 8, and a written reason excusing 61 to 100 lines. Q22 goes to a legal adviser (`PLAN.md` §10).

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
Is the Logging screen always run on a machine with a desktop in front of the logger (not over SSH)? Which GPUs do those machines have? Is test machine A like them?
*Why:* MagPlay needs a desktop session and a GPU (Vulkan, or GL as the fallback). Over SSH with no display it can only report `no_gpu`.
*Default:* local desktop sessions on Ubuntu 26.04; test machine A stands in for them.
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
The cost: XWayland windows can look soft on scaled (HiDPI) screens, and it is the older path. The spike (S0.4) will show what works on test machine A before anything is decided.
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

**Q18. Can you give us a few real proxies for testing on test machine A?**
Two or three 320p proxies and one HQ proxy, from material that may be shown in test reports (no real people's names in the titles). They stay out of git.
*Blocks:* the M1 hardware test.

*Q20 moved to section G, with more findings.*

## F. Magvault's own docs

**Q19. Will Magvault's plan be brought up to date?**
Magvault's PLAN D35 still lists "does Logging need a player" as open, and its playback section and Logging mockup describe mpv and 5-second arrow seeks. The owner decided on 18 December 2026 that Logging uses MagPlay. When does Phase 8 need M1?
*Blocks:* nothing on MagPlay's side; it helps both teams read the same plan.

## G. Second round (19 December 2026)

The full findings, with the commands and numbers, are in MagPlay's `docs/audits/open-questions-20261219.md`. Magvault was read at `09eed9d`.

**Q20. Channels lost in the proxies, and 12-channel streams with no proxy.**
Magvault encodes each audio stream as it is (`-map 0:a?`, no `-ac`) to AAC, in all three shipped profiles. Camera files rarely say which speaker each channel is for, so FFmpeg guesses a layout from the count. For 3, 6 and 8 channels the guess (2.1, 5.1, 7.1) has a low-frequency channel, and FFmpeg's AAC encoder keeps only the lowest frequencies of it. Measured with a 1 kHz tone on every channel, `-c:a aac -b:a 128k`:

| Channels in one stream | FFmpeg's guess | Today's proxy |
|---|---|---|
| 1, 2, 4, 5, 7, 16 | mono, stereo, 4.0, 5.0, 6.1, hexadecagonal | every channel kept |
| 3 | 2.1 | channel 3 lost (about 48 dB down) |
| 6 | 5.1 | channel 4 lost |
| 8 | 7.1 | channel 4 lost |
| 12 | 7.1.4 | **the encode fails**: AAC refuses the layout, so the clip gets no proxy |

Speech on a lost channel cannot be understood in the proxy. The originals are untouched. Sources with one mono stream per channel are not affected. Found with FFmpeg 8.0.1 on Ubuntu 26.04 and 6.1.1 on 24.04.

Three ways we tried, each keeping every channel:

- **A. Relabel** the stream to a layout of the same count with no low-frequency channel before AAC (`channelmap=map=0|1|…:channel_layout=3.0`, `6.0`, `octagonal`). Same size, same streams. Does not fix 12 channels.
- **B. Split** each stream of three or more channels into one mono AAC stream per channel (`channelsplit`, then `aformat=channel_layouts=mono` on each). Works for any count; 2.4 to 3.2 times the audio size at 48k per channel. Today 8 channels share 128k, about 16k each.
- **D. Opus** with independent channels (`-c:a libopus -mapping_family 255`). Works for any count; 1.3 to 1.7 times the size; changes the proxies' codec.

MagPlay plays all three; its flat channel numbers (PLAN §2, item 6) stay the same with each, so a channel chosen by number is the same channel. MagPlay's side recommends **B**: no layout is ever guessed, it stays AAC, and it works for every count.

**What we ask:** your recommendation, and why. Also: does anything other than MagPlay read the proxies (an editor's proxy workflow, for example), which would rule a choice out? How would Magvault find and re-encode the proxies already made (clips with a 3-, 6- or 8-channel stream), and the 12-channel clips that have none?
*Blocks:* nothing on MagPlay's side.

**Q21. Functions over 60 lines.**
MagPlay's rulebook (as Magvault's) says: aim for functions under about 60 lines, split anything over 100 or explain why. MagPlay starts with every compliance count at zero, so its measure now fails any function over 60 lines, even with a written reason. Magvault has 27 functions over 60 and treats the count as a ratchet. MagPlay's side recommends: a written reason in place (`§22 allowed: <why>`, as for MagPlay's other in-place exceptions) excuses 61 to 100 lines; over 100 always fails.
**What we ask:** your recommendation, from living with the rule. Which functions over 60 does Magvault keep on purpose, and would you keep the 60-line count strict if you started again at zero?
*Blocks:* nothing; the coding session keeps functions short meanwhile.

**Q22. FFmpeg's licence and the shared PPA.**
MagPlay (Apache-2.0) links FFmpeg's libraries. Ubuntu builds FFmpeg with `--enable-gpl` and links x264, x265 and Xvid into `libavcodec`, so MagPlay's packaged binary is linked with GPL code. Magvault runs `ffmpeg` as a separate program, so its position differs; but both will ship from Magvault's PPA (MagPlay PLAN §11).
**What we ask:** has Magvault's packaging (its Phase 9) had this looked at, for the PPA as a whole? Is there an adviser both projects should ask, and anything Magvault's `debian/copyright` already does that MagPlay should copy? This is a licensing question: the owner decides after advice; we only ask for what you know and recommend.
*Blocks:* MagPlay's M5 (packaging), not before.

## H. Third round (20 December 2026): for Magvault to check

MagPlay at `b26b976`, after Magvault's D54 (`a3afcd5`). These are decisions already made or behaviour already built; we ask you to check them against Magvault and say if anything clashes.

**H1. How we read D54.** A new proxy has as many audio streams as its source has channels, all mono, in the source's order, so MagPlay's flat channel number *n* is the camera's CH*n*+1. Proxies and HQ files made before Phase 8 keep stereo and multichannel streams and play the same way. MagPlay handles up to 16 mono streams a clip. Our fixtures gain clips with 8 and 12 mono streams.
**What we ask:** is that the shape the encoder will write, in HQ and custom jobs too? Is 16 a safe upper count (the most channels a source you know of has)?

**H2. `lr` (owner, 20 December).** With `audio` `map: "lr"`, the chosen channels go left, right, left, right… **in camera order** (by flat channel number), whatever order the command lists them in; each side mixes its channels at equal level. `channels: [0, 1]` plays CH1 left and CH2 right; `[0, 1, 2, 3]` plays CH1 and CH3 left, CH2 and CH4 right; one channel plays left only. The default stays `mix`: every channel as mono, on both sides. MagPlay's owner wants the host to decide: MagPlay plays all channels mono unless the host chooses channels or asks for `lr`.
**What we ask:** does this fit how Logging will offer channel choice (Q11)? Should a single channel under `lr` play on both sides instead?

**H3. The window's close button (owner, 20 December).** MagPlay never closes itself. A close request from the desktop (the title bar's ×, sway's kill binding) is logged and ignored; only `quit`, or the host closing MagPlay's standard input, ends it. Magvault is not told today.
**What we ask:** would Logging want an event when someone asks to close the window? It would be an addition to `magplay/1`, for MagPlay's owner to decide.

**H4. Built in M1, for Magvault's side of the protocol.**
- `hello` carries `software` (true when the CPU draws), beside `backend` (`vulkan` or `gl`).
- No Wayland session: an `error` with code `no_display` and no `hello`, exit code 1. No GPU or software renderer that can draw: `no_gpu`, exit 1. An unknown switch: exit 2.
- The window remembers its size only; position and staying on top are the compositor's. The Wayland app id is `magplay`, for sway's `for_window` rules on the logging stations.
- `--headless` runs MagPlay with no window, for Magvault's own tests.
**What we ask:** anything here that Magvault's host code would handle differently?

**H5. A decode failure in the middle of a clip.** Today MagPlay logs it and the picture stops at the last good frame. We could send `error` with code `decode_failed` and no `id`, the first error that answers no command.
**What we ask:** would Logging act on it (tell the logger, mark the clip), or is the log enough? Your view goes to MagPlay's owner.

**H6. For Magvault's About page** (from MagPlay's licence review, 19 December): Ubuntu builds FFmpeg with `--enable-gpl`, so its libraries are GPL-2+; "LGPL-2.1+ or GPL" in `share/third-party.txt` reads better as GPL-2+ for Ubuntu's packages.

## I. Fourth round (24 December 2026): for Magvault to read, no answer needed

Written by the cloud session with M3 to M5 built (M3 on the stick for its hardware test; M4 and M5 on branches until it closes). Nothing here changes an answer already given; it is what a host author needs to know, and where it is written.

- **The protocol has its own document now:** `docs/protocol.md`, with an example from a contract transcript for every command, event, error code and exit code, checked by `tests/protocol-doc.sh`. PLAN §4 points there. `docs/host-guide.md` says what each command does, step by step.
- **`audio` is checked against the clip open now** (host guide §5): a channel the clip does not have is `bad_value`; with no clip open any may be chosen. A host that wants channels for the next clip sends `audio` after `opened`, not before `open`.
- **Keys** (host guide §8): every key MagPlay does not keep goes to the host as a `key` event, named as crossterm names it, Shift in `mods` only with a named key; `keys` with `own` says which of MagPlay's keys it keeps (names without Shift). Logging's `b`, `2`, `o`, `m` and the rest reach the host untouched.
- **Timecode** (host guide §3 and §4a): the file's tag wins over `start_tc`; `tc` in `position` is written with `;` before the frames on a drop-frame clip, and `seek` by `tc` takes that form.
- **Reverse** stops paused at frame 0 and `loop` is a setting kept across clips (host guide §4 and §4c); the overlay is on from the start and `overlay` with `on` false hides it, meters included (host guide §6).
- **The package** builds offline (`debian/`), and `magplay(1)` is in it. The PPA upload waits for the owner (maintainer's address, version in line with Magvault's) and the lawyer's answers of 19 December.

## J. Fifth round (24 December 2026): the proxy sheet

**Q23. Will Magvault's Phase 8 proxies follow `docs/proxy-spec.md`?**
M4's hardware test found the real proxies keep a keyframe every ten seconds (x264's default: Q1 said Phase 8 would set one a second, and it is not built yet), so a seek inside a GOP decodes up to 250 frames, 130 to 185 ms on the test machine against a 100 ms target. The owner had Magvault adjust the proxies; the sheet is MagPlay's side: each rule with its reason and its check, the ffmpeg lines in the profiles' terms (`default-320p`, `default-320p-gpu`, `hevc-hq`), and `tests/proxy-check.py`, which checks a file with ffprobe alone, for Magvault's encoder tests. Beyond what Q1 and D54 already plan it asks for: closed GOPs in HEVC (`open-gop=0`: x265's default is open), `-fps_mode cfr`, `setsar=1`, and the start timecode carried on purpose (`-timecode` from ffprobe's tag). One thing found writing it: `channelsplit`'s outputs are labelled `FL`, `FR` and the AAC encoder refuses them; each needs `aformat=channel_layouts=mono` (the sheet's line has it).
*Blocks:* the seek target on real proxies (M3.8); every 320p proxy's re-encode (D53).

*Answered by Magvault the same day* (its `docs/magplay-answers.md` section I; decided as its D58): yes, with three corrections, all taken into the sheet at once — the width from the display aspect (`scale=w=round(dar*320/2)*2:h=320`), not `scale=-2:320`, which squeezed anamorphic footage; the range tag always `tv`, since the pixels are converted to limited range; the audio split by channel number (`asplit`, `pan=mono|c0=cK`), since `channelsplit` needs a named layout and 13 or 20 channels have none. Also decided: a gap in the source is filled by repeating the frame before (`cfr` with `-r`), HQ keeps a keyframe every second, and the checker goes into Magvault's tests with a `--source` check of the displayed shape (added to MagPlay's copy). Built now, ahead of Phase 8, with every proxy encoded again (D53).

