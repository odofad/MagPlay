# MagPlay Testing Guidelines

These guidelines expand section 7 of the coding rulebook. They follow Magvault's (`docs/testing-guidelines.md` in `odofad/magvault`), adapted to a player: the terminal screens become a window and a sound device, the e2e scripts become protocol transcripts. They apply to all new and changed tests. The coding rulebook and `PLAN.md` take precedence if anything conflicts.

Sources: Magvault's testing guidelines, the Microsoft Pragmatic Rust Guidelines 2026.6 (M-INTEGRATION-TESTS, M-TAUTOLOGICAL-TESTS, M-MOCKABLE-SYSCALLS, M-TEST-UTIL), as Magvault's.

## 1. What to test

Test observable behaviour and contracts, not implementation details.

- A test should fail when something a host or a person depends on changes: the frame shown, the events sent, the sound heard, the error code.
- Prefer one focused test that would have caught a real bug over broad happy-path coverage.
- Do not write tautological tests that restate a constant or mirror the implementation's own logic (M-TAUTOLOGICAL-TESTS). A frame test checks the number burnt into the picture, not the index the code computed.
- Every bug found by hand or on hardware gets a regression test before the fix is done.

## 2. Layers

| Layer | Where | What it covers | When it runs |
|-------|-------|----------------|--------------|
| Unit | `#[cfg(test)]` next to the code | Rationals and time conversions, timecode, the channel list, mixing maths, the frame cache's bounds, the command state machine, protocol parsing | Fast suite, every commit |
| Headless | each crate's `tests/`, `magplay-core` on fixtures, no window, no sound device | Open, seek, step, shuttle, the frames and samples delivered, errors on bad files | Fast suite (short set), full suite (every fixture) |
| Contract | `tests/contract/`: the binary with the window off, driven by transcripts | Every command and event of `magplay/1`, error codes, exit codes, log lines | Fast suite |
| Sync | headless, null audio sink, one minute | Picture and sound in step (PLAN §5) | Full suite |
| Hardware | the client machine of the current test stage, on Wayland | Vulkan and GL, real sound, real Magvault proxies, the timing targets, the screen | After touching decoding, clocks, sound, drawing, the window or keys; before each release |

The contract layer is MagPlay's e2e. Do not invent another one.

## 3. Naming

Test names read as a behaviour statement. Prefer:

- `given_<context>_when_<action>_then_<outcome>`, or
- a short snake_case description of the contract.

Examples:
- `given_gop_250_when_seek_to_frame_249_then_frame_249_is_shown`
- `step_back_from_frame_0_stays_at_0`
- `drop_frame_timecode_skips_00_and_01_except_every_tenth_minute`
- `unknown_command_gets_bad_command_and_reading_continues`

## 4. Assertions

- Prefer `assert_eq!` / `assert_ne!` when the values matter.
- Add a short message when the failure would otherwise be unclear (which fixture, which frame).
- One behaviour per test; related assertions on that behaviour are fine.
- Never match errors by their message text. Match on `ErrorCode`, or the `code` field of an `error` event, or the exit code.

## 5. Fixtures

PLAN §5: fixtures are made by script and never committed.

- `fixtures/make.sh` makes every clip into `fixtures/out/` (ignored by git) with FFmpeg's test sources. It is deterministic: running it twice gives the same streams. It writes a `fixtures/out/manifest.txt` (`format: magplay-fixtures/1`) listing each clip and what it holds, which the tests read.
- Each clip carries:
  - its **frame number** burnt in twice: as text for people, and as a machine-readable code (a row of large black and white blocks, one per bit) that survives 320p H.264. Tests read the code, never the text;
  - each **audio channel as its own tone**, at a frequency listed in the manifest, so a test can tell channels apart;
  - a **white flash with a beep** on every whole second, for the sync test.
- The set (PLAN §5): 23.976, 25, 29.97 with drop-frame timecode, 50 and 59.94; GOPs of 1, one second rounded up (as Magvault's proxies) and 250; 2, 4 and 8 channels in AAC; files with 4, 8 and 12 mono streams (one AAC stream per channel, 48 kbit/s each, as Magvault's proxies since its D54); one file with a timecode tag and one without; clips tagged BT.709 and BT.601 and one with no colour tags; an HEVC 8-bit and an HEVC 10-bit HQ-style clip; and broken files (truncated, not media, no video) for the error codes.
- The **short set** for the fast suite is a few seconds of 25 and 29.97 at a GOP of one second with 2 channels, and the broken files (`set: short`). The full suite uses every fixture.
- The **manifest** is `key: value` lines: a head, then one block per clip, with an empty line between them. Its keys:
  - `clip`, `set` (`short` or `full`), `holds` (for people), `sha256`;
  - `codec`, `size`, `pixels` (FFmpeg's name), `rate`, `frames`, `gop` (a keyframe every so many frames, from 0), `timecode` (or `none`);
  - `colour`: `bt709` or `bt601`, then `limited` or `full`; or `none` when the file has no tags;
  - `code`: the block code's left, top and the size of a square, in pixels. **The block code** is 16 squares in a row, white for 1 and black for 0: 1, 0, then 13 bits of the frame number (highest first), then a bit that makes the number of white squares among the last 14 even. Read the middle of each square, and take white and black from the first two;
  - `flash`: the white frames, each the nearest to a whole second. The beep starts on the second itself, so the two are at most half a frame apart. The block code and the text stay readable on a white frame;
  - `bars`: the size of a bar, then the colours from left to right as RGB, along the top of the picture;
  - `audio`: one line per stream: its layout, then the tone of each channel in Hz;
  - on broken files, `error` (the code `open` must give), or `packets` (the whole video packets the file holds) and `damaged` (the packet that was overwritten).
- In an AAC stream of 6 or 8 channels, the fourth is the low-frequency channel: AAC keeps only its lowest 280 Hz or so. `ch8.mp4` has a 160 Hz tone there and no beep.
- `tests/fixtures.sh` checks the clips against the manifest without using the script that made them: every frame's code and time, the flashes, keyframes, tones, beeps and bars. The fast suite checks the short set; the full suite checks every clip and makes them a second time, to see that the files are the same. A new kind of clip or key is added to `tests/fixtures/check.py` in the same commit.
- The script follows the rulebook's rules for external tools (§10): no shell interpolation of names, `LC_ALL=C`, a timeout per run.
- A test that needs a fixture that is missing **fails** and says to run `fixtures/make.sh`. It never skips silently. The suite runs the script first when `fixtures/out/` is missing or older than the script.

## 6. Devices, clocks and time

- Unit and headless tests need no GPU, no window and no sound device (M-MOCKABLE-SYSCALLS). The sound device and the clocks sit behind traits; tests use labelled doubles: `NullAudioSink` (takes samples at the device rate, keeps the last second for checks), `ManualClock` (time moves only when the test says).
- The contract tests run the real binary with the window turned off by a test switch (PLAN §5) and a null sink.
- Poll instead of sleeping. A fixed sleep is allowed only when the test documents why polling cannot work.
- Every test that runs the binary or a decoder has a timeout. A hung player fails the test, it does not hang the suite.

## 7. Protocol transcripts

The contract layer is MagPlay's version of Magvault's behaviour recording.

- A transcript in `tests/contract/` is the lines a host sends, and the reference copy is the lines MagPlay must answer, the log lines it must write and its exit code.
- Fields that vary by machine (`version`, `backend`) are marked in the reference and checked for shape, not value.
- A line `# wait: NAME` in a transcript holds the lines after it until MagPlay has written the event NAME, or an error with that code: for what MagPlay says on its own and in its own time, such as `decode_failed`. What it waits for is deterministic by construction (a step onto a frame the file lacks), never a count of `position` events while playing.
- Every command, event, field and error code in PLAN §4 is in at least one transcript. Adding to the protocol adds to the transcripts in the same commit.
- Reference copies change only through the contract script's `--update` switch, never by hand, and the commit names the behaviour change (as Magvault's golden files).
- Old transcripts are never edited to fit new behaviour within `magplay/1`: the protocol only adds (coding rulebook §15). If an old transcript fails, the change broke the contract.
- Changing log wording or exit codes updates the reference copies and the docs in the same change.

## 8. Timing targets

PLAN §2's targets (first frame under 300 ms, seek under 100 ms, step back in the cache under 20 ms, under 15 % of one core) are measured on hardware, in a release build, and written in the test report. CI machines vary too much for them to fail a build. The headless tests check that the work is bounded (frames decoded per seek no more than one GOP, no decode on a cached step back), which keeps the targets reachable.

## 9. Fast suite vs full suite

As Magvault (its compliance plan, Q3):

- **Fast suite** (`tests/run.sh fast`, under a minute): rustfmt check, the compliance measures, Clippy `-D warnings`, the fixtures, unit and headless tests on the short set, the contract transcripts, the third-party list, the manual page, the protocol document. Before every commit.
- **Full suite** (`tests/run.sh full`, about eight minutes with the package): everything above, plus headless tests on every fixture, the one-minute sync test, the window in a headless sway (where `sway` is installed), a release build, and the package built offline (where `dpkg-buildpackage` is installed). Before every push and at the end of each milestone. A part whose tool is missing is named at the end, never passed over in silence.

Both run with `--offline` and with Rust 1.93, as the PPA build does on Ubuntu 26.04.

The fast suite must still fail on:
- any change to the protocol's lines, error codes, exit codes or log wording;
- a frame shown that is not the frame named, in the short set;
- a compliance count above zero.

## 10. Hardware tests

Hardware tests follow Magvault's test stages (its PLAN D43; MagPlay PLAN §11): **pre-alpha** (now) on **the roaming stick**: a USB stick with Ubuntu Server 26.04 docked into different machines (first an old ThinkPad), where MagPlay runs under sway; **alpha** on the ThinkPad client; **beta** on the logging station, an HP EliteDesk 705 G4 (integrated Radeon, Vulkan through RADV). The stick replaced test machine A and test machine B on 19 December 2026 (PLAN §11). Each report names the host the stick was docked into. The ThinkPad and then the 705 G4 repeat the hardware test on their own GPUs. Each report records its machine. MagPlay runs under GNOME (Ubuntu Desktop) and sway (Magvault's Ubuntu Server logging stations); a hardware test says which compositor it ran under, and sway is covered on Magvault's station. A hardware test is needed after touching decoding, the clocks, sound, drawing, the window or keys, at the end of each milestone, and before each release. Machine-only tests are not a substitute. The rules apply whoever runs the test (a person or a bot); the test prompt names the steps.

**Before**
- Build the named commit in release mode and record the sha256 of the binary.
- Record the machine (the current stage's, unless the prompt names another): CPU, GPU and driver (Mesa or vendor, with versions; real or emulated), the Vulkan loader, the compositor, the sound stack (PipeWire, or ALSA alone) and the device, the FFmpeg library versions, the Ubuntu release (26.04).
- Make the fixtures with `fixtures/make.sh` from the same commit. Bring at least one real Magvault 320p proxy and, when the step needs it, an HQ proxy.

**During**
- **No commits to the branch under test (`dev2`, unless the prompt names another) while a hardware test is open** (as Magvault). The test runs on a named commit; the coding session waits, or works on another branch, until the report is committed.
- Passwords (for `sudo` when installing on the stick) are typed by the owner only, never into a file, a command line, the report or a capture.
- Drive MagPlay through a small host script that records every line in both directions with a timestamp (`host-transcript.txt`). That transcript is the main evidence, as tmux text captures are for Magvault.
- Run each step on Vulkan and on the GL fallback (forced with the backend switch), as the prompt says. MagPlay runs on Wayland only.
- Measure the timing targets from the transcript's timestamps.
- Stop at the first blocking FAIL. Make no code changes. A non-blocking FAIL (display only) is recorded and the run goes on.
- A slip (a wrong command, a file in the wrong place) is recorded in the report with what was done about it.

**After**
- Put the machine back as the prompt says: MagPlay and its test windows closed, nothing installed or changed without the owner's yes.
- Write the report to `MagPlay/docs/tests/<area>-<what>-<commit>-<YYYYMMDD>.md` in the repo `odofad/test-evidence`, with captures in `MagPlay/docs/tests/assets/<same name>/` there. Nothing of it goes into this repo.
- The report has: the status line; the machine; the rules kept (and any broken); a PASS / FAIL / SKIPPED table, one row per step; each step's evidence (transcript lines with timestamps, log lines, captures); the timing table against PLAN §2; the screen review (section 11); numbered findings, each with a suggested fix; the sha256.
- Captures and transcripts must not hold media beyond single frames, nor real people's names from a real proxy's title: use the clip's file name or a test title.

## 11. Screen captures and the screen review

The window is checked by looking at it, as Magvault's screens are checked by reading them. A cut-off overlay, a wrong colour or a stretched picture passes a PASS / FAIL step but is still a defect.

**What to capture**
- Every window state a step passes through.
- At each milestone's end, these states at the **smallest window size** and at **full screen**: empty window (no clip), a clip opened and paused at frame 0, playing with the overlay, the overlay off, each shuttle speed shown in the overlay, an 8-channel clip's meters, a 4:3 clip and a 16:9 clip (letterboxing), an `error` after a bad `open`.
- The smallest window size is set in M1 and recorded in `PLAN.md`.

**How**
- Text first: the host transcript and the log are what is reviewed, searched and compared between builds.
- A PNG per state, taken with the compositor's own tool (GNOME's screenshot, or `grim` on a wlroots compositor such as the logging station's tiling one), named `cap-<step>-<what>-<size>.png`.
- Each run's captures get an `index.md` beside them: one line per capture with the state, the size, the backend, the session and the file name. A state with no capture is listed as not captured, with why.

**The screen review**
Every capture is looked at, not only those of failed steps. The report has a "Screen review" section listing, per capture where something is wrong:
- overlay text cut off or overlapping (timecode, frame number, title, speed);
- the frame number in the overlay differs from the number burnt into the picture;
- the picture stretched, cropped or not centred;
- colours wrong for the stream's tags (a BT.709 clip shown as BT.601, limited range shown as full, an untagged clip not shown as BT.709);
- a meter for a channel the clip does not have, or missing for one it has;
- wording that differs from the docs.

Stutter, tearing and sound out of step are noted from watching, with the step and the time in the transcript.

## 12. Test functions and files

- Test functions are exempt from the 60/100-line function limits (as Magvault, its Q6).
- Test files still split at about 800 lines.

## 13. What not to do

- Do not add `thiserror` or `anyhow` to make tests easier. Use `ErrorCode`.
- Do not commit media, not even a short clip. Make it with the script.
- Do not check a frame by the index the code computed: read the burnt-in code.
- Do not cache a failure in a test double that production code would retry.
- Do not need a GPU or a sound device in the fast or full suite.
- Do not edit an old contract transcript to make a new change pass.
- Do not leave a hardware bug without a regression test.

## 14. Checklist for a new or changed test

- [ ] Tests a contract or observable behaviour, not an implementation detail
- [ ] Named so the failure explains the contract
- [ ] Uses `ErrorCode` (or the event's `code`, or the exit code) rather than message text
- [ ] Reads frames by the burnt-in code, channels by their tone
- [ ] Setup is visible; doubles are labelled
- [ ] Polls instead of sleeping, or documents why not; has a timeout
- [ ] Runs in the fast suite if it is a unit test or on the short set
- [ ] Regression test exists if this is a hardware-bug fix
- [ ] Protocol, log or exit-code changes are in the transcripts and the docs
