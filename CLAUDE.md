# Working on MagPlay

- A new session starts with `docs/handover.md`: what MagPlay is, who is who, where everything is, how to work, what is next and what trips people up.
- Start with `PLAN.md`: the requirements, the design, the protocol `magplay/1` and the milestones (M0–M5). Build in the order of `docs/build-plan.md` (S0, then M0–M5 step by step), and mark each step done (✓) in the commit that finishes it. A step blocked by a question in `docs/magvault-questions.md` waits for its answer.
- Before writing code, read the **Owners table** in `docs/architecture.md`. Go through each thing's owner; never around it. A change that adds or moves an owned thing updates its row in the same commit (coding rulebook §2).
- House style is Magvault's, adapted in this repo's `docs/`: `design-philosophy.md`, `coding-rulebook.md`, `commit-rulebook.md`, `testing-guidelines.md`. Read them before the first commit. Where they differ from Magvault's (`odofad/magvault`), this repo's win.
- Before every commit: `tests/run.sh fast`. Before every push: `tests/run.sh full`. One logical change per commit.
- Install the pre-push hook once per clone: `git config core.hooksPath tests/hooks`.
- No compliance count may rise above zero. Contract reference copies change only with the contract script's `--update`, and the commit names the behaviour change.
- No commits to the branch under test (`dev2`) during an open hardware test (testing guidelines §10).
- A new key goes into `docs/key-command-parity.md`, a new format into `docs/formats.md`, a new crate into coding rulebook §11, each in the same commit. Anything a host can see change (an event, a field, an order, an error, a switch, a key, what is built) updates `docs/host-guide.md` in the same commit, with its date line.
- Test fixtures are made by script (PLAN §5). Never commit media files.
- The protocol is a contract with other programs, written in `docs/protocol.md` with an example from a transcript for everything in it (`tests/protocol-doc.sh` checks them). Change it only by adding, with the doc and a transcript in the same commit. Removing or changing the meaning of anything is `magplay/2`, and that is the owner's decision.
- Decisions go into `PLAN.md` with their date. Open points (PLAN §10) are the owner's to decide: ask, don't guess.

## Bug reports and test results

- Bots report bugs as Forgejo issues labelled `bot` + `bug`, never as GitHub issues.
- Each failed test step becomes one Forgejo issue labelled `test-failure`, with the plan step id, commit and host, and a link to the evidence.
- Full test reports, screenshots and logs go to odofad/test-evidence, never into the code repo or the issue.
- Fixes reference the issue (`fixes #N`).
- Work happens on dev2, never directly on dev or main.
