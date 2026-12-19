# Open questions: findings and recommendations, 19 December 2026

The answer to `docs/prompts/open-questions.md`, from the cloud session. For each question: what was found, the choices, and a recommendation. **The owner decides.** Nothing in the code or the rules changes until then; the decision goes into `PLAN.md` §11 and closes the question where it stands.

Magvault was read at `09eed9d`. The audio tests below ran with FFmpeg 6.1.1 (Ubuntu 24.04, in the cloud); the stick found the same fault with FFmpeg 8.0.1 on Ubuntu 26.04.

---

## 1. Q20: channels lost in Magvault's proxies

### What happens

Magvault encodes every audio stream as it is (`-map 0:a?`, no `-ac`) with the profile's codec: AAC in all three shipped profiles (`default-320p`, `default-320p-gpu` at 128k, `hevc-hq` at 192k). Camera files rarely say where each channel belongs, so FFmpeg guesses a speaker layout from the channel count. Some of those guesses have a low-frequency (LFE) channel, and FFmpeg's AAC encoder codes the LFE channel as such: only its lowest frequencies survive.

Measured with a 1 kHz tone on every channel, decoded back and measured one channel at a time (`pan`, `volumedetect`):

| Channels in one stream | FFmpeg's guess | Today's proxy (`-c:a aac -b:a 128k`) |
|---|---|---|
| 1, 2, 4 | mono, stereo, 4.0 | every channel kept (the stick's tests) |
| **3** | 2.1 | **channel 3 lost** (−71 dB against −23 dB) |
| 5 | 5.0 | every channel kept |
| **6** | 5.1 | **channel 4 lost** (−72 dB) |
| 7 | 6.1 | every channel kept |
| **8** | 7.1 | **channel 4 lost** (−71 dB) |
| **12** | 7.1.4 | **no proxy at all**: the AAC encoder refuses the layout and the encode fails |
| 16 | hexadecagonal | every channel kept |

3-channel streams and the 12-channel failure are new; Q20 named 6 and 8. Streams of one mono channel each (common on cameras) are never affected.

### The choices

| | How | Every channel kept | Size against today | Stream layout of the proxy | Codec |
|---|---|---|---|---|---|
| **A. Relabel** | Before AAC, give the stream a layout of the same count with no LFE: `channelmap=map=0\|1\|…:channel_layout=3.0` / `6.0` / `octagonal` | Yes for 3, 6 and 8 | Same | Unchanged | AAC |
| **B. Split** | Each stream of more than two channels becomes one mono AAC stream per channel (`channelsplit`, then `aformat=channel_layouts=mono` on each) | Yes, any count (12 included) | 2.4× (6 ch) to 3.2× (8 ch) at 48k per channel | One stream per channel | AAC |
| **D. Opus** | `-c:a libopus -mapping_family 255` (independent channels, no layout) | Yes, any count (12 and 16 tried) | 1.3× to 1.7× at 128–192k | Unchanged | Opus in MP4 |

- **A** is the smallest change, but it is a table of layouts by count, and it does not fix 12 channels: AAC refuses a 12-channel layout without LFE too.
- **B** needs no guessing at all and works for any count. It changes the proxy's streams, not its channels: MagPlay's **flat channel numbers stay the same** (PLAN §2, item 6, counts channels across streams in order), so a host choosing channel 3 gets the same channel as before. Each channel also gets its own bitrate; today 8 channels share 128k, about 16k each, which is thin for speech.
- **D** is exact and the smallest of the exact ones, but it changes the proxies' codec. MagPlay plays Opus (it decodes with FFmpeg); whether anything else reads Magvault's proxies (an editor's proxy workflow, for example) is Magvault's to say.

### What it means for MagPlay

Nothing in MagPlay's code or protocol changes with any of the three: MagPlay lists the channels the file has (`opened.audio`) and numbers them flat. With B, `opened.audio` shows more streams of one channel each; the flat numbers are the same.

### Proxies already made

Only proxies of sources with a 3-, 6- or 8-channel stream are affected; their originals are untouched. Magvault keeps each clip's `audio_streams` and `audio_channels`, so it can find them, and re-encode them once its encoder is fixed. Clips with a 12-channel stream have no proxy yet. The HQ profile is affected the same way.

### Recommendation

**B: one mono AAC stream per channel for any stream of three or more channels**, at about 48–64k per channel. It is the only AAC choice that keeps every channel for every count, it never guesses a layout (Magvault's rule: "channel count and layout stay identical to source"), and MagPlay's channel numbers do not change. If the size matters more, D is the next choice. Either way, Magvault re-encodes the affected proxies. This is Magvault's code: hand Q20 and this section to the Magvault team.

---

## 2. PLAN §10: does a function over 60 lines always fail?

### What the rules say

- Coding rulebook §22: *aim* for functions under about 60 lines; *split* anything over 100, *or explain why in an `#[expect]` reason*.
- Coding rulebook §1 (as written by the test session at M0.2): every count is zero and stays there; an `#[expect]` quiets Clippy but not the measure. The measure `functions_over_60_lines` therefore fails the suite at 61 lines, reason or not.

The two disagree. Magvault, whose rule this is, has 27 functions over 60 lines and treats the count as a ratchet that may only go down; it does not fail at 61.

### The choices

1. **Strict:** 61 lines always fails. Simple, but it pushes code apart where one long function reads best: a `match` over every protocol command, `wgpu`'s pipeline setup (long, flat descriptor structs), a table of key names.
2. **A reason excuses 61–100:** a comment `§22 allowed: <why>` on the line before the function, the same way the measure already accepts `§14 allowed:` and `§7 allowed:`. Over 100 always fails: split it. (Clippy's `too_many_lines` already stops at 100.)
3. **A reason excuses any length**, as §22 is written today.

### Recommendation

**Choice 2.** It keeps §22's meaning (60 is an aim, 100 is a limit), uses the escape the measure already has, keeps every excuse written down where a reviewer sees it (`tests/compliance.sh --list functions_over_60_lines` lists them), and never lets a function past 100. The test session then changes the measure, §1 and §22 in one commit.

---

## 3. PLAN §10: FFmpeg's licence

**This section gathers facts for whoever advises the owner. It is not legal advice, and it does not settle the question.**

### The facts

1. **MagPlay** is licensed Apache-2.0 (`LICENSE`, `NOTICE`). It links FFmpeg's libraries (`libavcodec`, `libavformat`, `libavutil`, `libswresample`) dynamically, through `ffmpeg-next`, from the system's packages.
2. **Ubuntu's FFmpeg is a GPL build.** `libavcodec62` on Ubuntu 26.04 depends on `libx264`, `libx265` and `libxvidcore` (the stick, 19 December 2026). On Ubuntu 24.04 (`libavcodec60`) the same, and the `ffmpeg` program reports `--enable-gpl` and `--enable-libx264`, without `--enable-version3`.
3. **FFmpeg's own statement:** FFmpeg is LGPL 2.1 or later, but if its GPL parts are used, the GPL (version 2 or later) applies to all of FFmpeg (ffmpeg.org, "License and Legal Considerations"). x264, x265 and Xvid are among the libraries that need `--enable-gpl`.
4. **Apache-2.0 and the GPL:** the FSF counts Apache-2.0 as compatible with GPL version 3, not with version 2. The Apache Software Foundation says the same, and that Apache-2.0 code can go into GPLv3 works but not the other way round.
5. **"Or later":** FFmpeg's GPL parts, x264, x265 and Xvid are all "version 2 or later", which lets a combination be distributed under GPL version 3.
6. **Magvault** runs `ffmpeg` as a separate program and does not link it; its situation is not MagPlay's.
7. MagPlay **decodes only**: it never calls the x264, x265 or Xvid encoders. They are in the process because `libavcodec` links them.
8. The PPA ships MagPlay's **source** next to its binary (Launchpad builds from source).

### The questions for the adviser

- Is the `magplay` binary package, linked against Ubuntu's GPL-built `libavcodec`, a combined work under GPL version 3? Does that change anything for Painted Dog TV, given that the source is published anyway?
- Does MagPlay's own source stay Apache-2.0 in that case? (The ASF's and the FSF's statements suggest yes, for the parts Painted Dog TV wrote.)
- Is anything needed in the package (a note in `debian/copyright`, the GPLv3 text) that M5.1 should add?

### The choices the adviser may weigh

1. Ship as planned: source Apache-2.0, the linked binary under GPLv3 terms, said in `debian/copyright`.
2. Build against an LGPL-only FFmpeg of MagPlay's own. This contradicts "the system's FFmpeg" (PLAN §3) and makes the package much heavier.
3. Licence MagPlay itself under GPLv3.
4. Run FFmpeg out of process, as Magvault does. A large redesign of decoding and seeking; not recommended for a frame-accurate player.

### Recommendation

None on the law. On the engineering side, choices 2 and 4 cost the most and change the design; choice 1 needs nothing changed before M5. The owner decides after advice, before M5 (packaging).
