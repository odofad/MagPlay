# Working on MagPlay

- Start with `PLAN.md`: the requirements, the design, the protocol `magplay/1` and the milestones (M0–M5). Build in the order of `docs/build-plan.md` (S0, then M0–M5 step by step), and mark each step done (✓) in the commit that finishes it. A step blocked by a question in `docs/magvault-questions.md` waits for its answer.
- House style is Magvault's, adapted in this repo's `docs/`: `design-philosophy.md`, `coding-rulebook.md`, `commit-rulebook.md`, `testing-guidelines.md`. Read them before the first commit. Where they differ from Magvault's (`odofad/magvault`), this repo's win.
- Before every commit: `tests/run.sh fast` (from M0; until then `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`). Before every push: `tests/run.sh full`. One logical change per commit.
- A new key goes into `docs/key-command-parity.md`, a new format into `docs/formats.md`, a new crate into coding rulebook §11, each in the same commit.
- Test fixtures are made by script (PLAN §5). Never commit media files.
- The protocol is a contract with other programs. Change it only by adding. Removing or changing the meaning of anything is `magplay/2`, and that is the owner's decision.
- Decisions go into `PLAN.md` with their date. Open points (PLAN §10) are the owner's to decide: ask, don't guess.
