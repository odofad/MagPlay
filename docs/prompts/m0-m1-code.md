# Prompt: write MagPlay's code, M0 and M1

For the Claude Code session that writes the code, in a clone of this repo on any Ubuntu 26.04 machine. Written 19 December 2026. Another session, on the roaming stick, builds the tests and runs the hardware checks.

## Before starting

1. Read `CLAUDE.md`, `PLAN.md` and everything in `docs/`, the Owners table in `docs/architecture.md` first among them. The S0 entry in `PLAN.md` §11 has the crate versions, what was proved and what was not.
2. The build needs these packages from Ubuntu's archive (no rustup): `rustc cargo rustfmt rust-clippy clang pkg-config libavcodec-dev libavformat-dev libavutil-dev libswresample-dev libasound2-dev libvulkan-dev ffmpeg`. If any is missing, ask the owner before installing.
3. `git pull`, then `cargo build --locked`. Keep `Cargo.lock` as it is: those versions are the ones proved with Rust 1.93.

## Who does what

| Session | Steps |
|---|---|
| **Code** (this prompt) | M0.4, M0.6, M0.7, M0.8, then M1.1 to M1.10 |
| **Tests** (the roaming stick) | M0.2 (`tests/compliance.sh` with the Owners check), M0.3 (`tests/run.sh`, `tests/hooks/pre-push`), M0.5 (`fixtures/make.sh`, the block code and the manifest), M0.9 (`tests/third-party.sh`), the hardware tests and their reports |

- Start with M0.7 and M0.8: they wait for nothing. M0.6 waits for M0.5, and M0.4 for M0.3.
- The unit, headless and contract tests named in a code step belong to that step and its commit. They are not left to the test session.
- The test session does not change code under `crates/`, and this session does not change `tests/run.sh`, `tests/compliance.sh` or `fixtures/`. If something there is wrong, tell the owner, who passes it on.

## Rules

- One step, one commit, marked ✓ in `docs/build-plan.md` in that commit (`docs/commit-rulebook.md`). A step that builds an owned thing fills in its row of the Owners table (drop the *(planned)* mark) in the same commit.
- No commits to `main` while a hardware test is open on the stick: wait, or work on a branch.
- Before each push: `tests/run.sh full` once it exists (commit rulebook §8). Before each commit: `tests/run.sh fast` once it exists; until then `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`.
- Both sessions work on `main`. Run `git pull --rebase` before each commit and before each push. Never force-push.
- Push only as the owner allows. Ask once at the start.
- M1.7 chooses the graphics adapter itself: a real GPU on Vulkan, then a real GPU on GL, then software (coding rulebook §19). `wgpu`'s own choice is wrong on some machines.
- Open the sound device in stereo and mix in MagPlay (M2). PipeWire would fold 8 channels down its own way.
- Open points are the owner's: ask, don't guess.

## Handing a step to the hardware test

M1.7 to M1.9 are checked on the stick. When they are pushed, tell the owner the commit and what to look at. M1 closes when the hardware test report is committed.
