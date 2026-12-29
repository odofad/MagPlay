# MagPlay Commit Rulebook

Rules for commits to the MagPlay repo. They are Magvault's (`docs/commit-rulebook.md` in `odofad/magvault`) with MagPlay's scopes and checks. The coding rulebook and `PLAN.md` take precedence if behaviour is involved.

## 1. One change per commit

- A commit does one thing: a milestone slice, a set of related fixes, a docs update, a new dependency, or a test report.
- Formatting, refactoring and feature changes stay in separate commits (coding rulebook §8).
- Do not mix a behaviour change with an unrelated cleanup.
- A module move or split is its own commit (coding rulebook §2).

## 2. Subject line

- Imperative mood, present tense: "Add …", "Fix …", "Update …", "Move …".
- Roughly 50–72 characters. Hard limit 72.
- No trailing period.
- Lowercase after the colon if a scope is used; capitalise the first word otherwise.
- Scope is optional. Use it when it helps: `core:`, `view:`, `protocol:`, `audio:`, `docs:`, `tests:`, `fixtures:`, `packaging:`.

Examples:
- `Add the frame cache, bounded by bytes`
- `Fix step back across a GOP edge at 29.97`
- `protocol: add the loop command`
- `docs: hardware test of M2 at 1a2b3c4`

## 3. Body

- Required when the subject alone does not say why, or when the change is non-trivial.
- Blank line between subject and body.
- Wrap at about 72 characters.
- Explain why, and what the host or the person sees. Not a line-by-line diff.
- Bullet lists are fine for related fixes in one commit.
- Reference the milestone, PLAN section or finding the change closes (M2, PLAN §4, finding 3).
- For fixes from a hardware test, name the commit that was tested and the machine.
- **A new crate** is justified in the body: what it does, why the standard library or an existing crate does not, which features are on (coding rulebook §11, PLAN §3).

## 4. What belongs in the same commit

- Code and the docs that describe its observable behaviour (`PLAN.md`, `docs/`).
- A protocol addition, its contract transcript, its tests and `PLAN.md` §4 and `docs/protocol.md`.
- A log-wording, error-code or exit-code change and the tests and reference copies that check it.
- A state-file format change, its version bump, its round-trip test and `docs/formats.md`.
- A new key, its command and `docs/key-command-parity.md`.
- A new crate, `Cargo.lock`, the table in the coding rulebook §11 and `share/third-party.txt` (`tests/third-party.sh --update`).
- A new or moved owner and its row in the Owners table (`docs/architecture.md`).
- A lower compliance count and the baseline change (it stays at zero).
- A test report on its own is fine when no code changed.

## 5. What does not belong

- Media files of any kind, including test clips. Fixtures are made by script (`fixtures/make.sh`) into `fixtures/out/`, which git ignores.
- Generated files that are already ignored (`target/`, `fixtures/out/`, vendored crates).
- Secrets, keys or tokens.
- Anything that identifies a person or a machine: people's names, machine names, addresses, a real clip's or production's name. Say the role ("the owner", "the test server", "test machine A") or use a made-up example. A test report names the hardware (processor, graphics card, driver), because the numbers depend on it.
- A drive-by reformat of unrelated files.
- Comments that record history or test dates (coding rulebook §6).
- Test reports, screenshots, captures and logs: they go to `odofad/test-evidence`.

## 6. Co-authors and trailers

- Human commits: no trailer required.
- When an agent wrote the change, add `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (or the agent that did the work) on its own line at the end.
- Do not invent other trailers unless a later tool requires them.

## 7. Before the commit

- `tests/run.sh fast` passes (testing guidelines §9).
- No new string literals for protocol words, states or codes.
- Relevant `PLAN.md` sections or docs updated if observable behaviour changed.
- A decision made in this commit is written into `PLAN.md` with its date.

## 8. Push

- Work goes to `dev2` on Forgejo, with a normal push after each tested batch: `tests/run.sh full` has passed, or the change is docs only.
- `dev` takes stable code only: one squashed commit from `dev2` through a pull request on Forgejo, once the full suite has passed, with no test evidence in it.
- Nothing goes to `main` or to GitHub unless the owner asks. No force-push and no deleted branch, on any branch, unless the owner asks.
- No commits to the branch under test (`dev2`, unless the prompt names another) while a hardware test is open (testing guidelines §10).
- A hardware test is required before the next milestone when the commit touched decoding, the clocks, sound, drawing, the window or keys (testing guidelines §10).
- A milestone closes with its hardware test report committed.

## 9. Message examples

Milestone slice:
```
M1: open and play video in a wgpu window

- hello, open, play, pause, position, state and quit
- frames shown at the clip's exact rate on the monotonic clock
- YUV planes uploaded as textures, converted in the shader

The fixtures at 25 and 29.97 play with position counting every
frame. Contract transcripts cover each new command.
```

Fix from a hardware test:
```
M2 sound fixes from hardware test (1a2b3c4, test desktop)

1. No underrun when PipeWire changes the device's period
2. Meters stay at their channel after a stream is muted
3. no_device logged once, not per open

A regression test covers 1 and 2. 3 is in the contract transcript.
```

New dependency:
```
Add rtrb for the audio thread's sample ring

The cpal callback may not lock or allocate (rulebook §18). std's
channels allocate on send. rtrb is a wait-free single-producer
single-consumer ring, preallocated once per clip.
```

Docs only:
```
docs: add the testing guidelines

Adapted from Magvault's, for a player: fixtures by script, headless
tests, protocol transcripts and hardware tests with screen captures.
```
