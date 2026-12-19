# Prompt: look at MagPlay's open questions

For a Claude Code session in the cloud, with this repo and, for question 1, `odofad/magvault`. Written 19 December 2026 by the test session on the roaming stick.

Look into each question and give the owner a recommendation with its reasons. **The owner decides.** Change no code or rules for these until they have. Read `CLAUDE.md` first.

1. **Q20 in `docs/magvault-questions.md`: the fourth channel of 6- and 8-channel audio is lost in Magvault's proxies.** Read how Magvault builds its audio arguments (`src/encoder/ffmpeg.rs`, `share/encoders/`). Work out how such a stream could be encoded with every channel kept, what that does to MagPlay's channel list (PLAN §2 and §4, `opened.audio`), and what happens to proxies already made. To see the fault, encode a file with a 1 kHz tone on every channel with `-c:a aac -b:a 128k` and measure each channel with `volumedetect`.
2. **PLAN §10, the 60-line limit:** should a written reason excuse a function over 60 lines?
3. **PLAN §10, FFmpeg's licence:** gather the facts for whoever advises the owner. This is a licensing question; do not settle it.

An answer the owner gives goes into `PLAN.md` §11 with its date, and the question is closed where it stands (`docs/magvault-questions.md` or PLAN §10) in the same commit.

## Where things stand

- The test session has finished M0.2, M0.3, M0.5 and M0.9. `docs/prompts/m0-m1-code.md` has the steps of the coding session, which can now do M0.4 and M0.6 as well as M0.7 and M0.8.
- The next hardware test is M1's, on the stick, once M1.7 to M1.9 are pushed. It needs two or three real 320p proxies and one HQ proxy from the owner (Q18).
