# Working on MagPlay

- Start with `PLAN.md`: the requirements, the design, the protocol `magplay/1` and the milestones (M0–M5). Work through the milestones in order.
- House style is Magvault's (`odofad/magvault`, `docs/coding-rulebook.md`, `docs/commit-rulebook.md`, `docs/testing-guidelines.md`). Read them before the first commit.
- Before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. One logical change per commit.
- Test fixtures are made by script (PLAN §5). Never commit media files.
- The protocol is a contract with other programs. Change it only by adding. Removing or changing the meaning of anything is `magplay/2`, and that is the owner's decision.
- Decisions go into `PLAN.md` with their date. Open points (PLAN §10) are the owner's to decide: ask, don't guess.
