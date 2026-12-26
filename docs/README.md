# MagPlay docs

Living documents stay in this folder. Test reports and reviews go in subfolders, as in Magvault (`docs/` in `odofad/magvault`).

## Root (current reference)

- `design-philosophy.md` — the principles MagPlay is built around
- `architecture.md` — the map of the code, and the Owners table: who owns each thing
- `glossary.md` — the terms used in the plan, the code and the docs
- `coding-rulebook.md` — coding rules for all new and changed code
- `commit-rulebook.md` — how commits are written and what they contain
- `testing-guidelines.md` — how tests are written and run, how a hardware test is run and reported
- `formats.md` — every format MagPlay reads or writes, with its version and test
- `key-command-parity.md` — every window key and the protocol command it runs
- `build-plan.md` — the order MagPlay is built in: a spike, then each milestone's steps, tests and hardware checks
- `host-guide.md` — how a host drives MagPlay and what it sees, as built: the behaviour around the protocol, step by step, with the test that checks each
- `magvault-questions.md` — questions for the Magvault team, and which build steps wait on them
- `handover.md` — for a new session or person taking the project over: what it is, who is who, where things are, how to work, what is next, what trips you up (26 December 2026)
- `protocol.md` — the protocol `magplay/1` for host authors: the commands, events, error and exit codes, each with an example from a contract transcript (M5.4; PLAN §4 points here)
- `proxy-spec.md` — what a proxy must be for MagPlay, rule by rule with the reason and the check, and the ffmpeg lines that meet it; `tests/proxy-check.py` checks a file (M5.6)

## Subfolders (made when first used)

- `prompts/` — instructions for a Claude Code session run on another machine (such as the roaming stick), started with one line: "Follow docs/prompts/<file>"
- `tests/` — moved: hardware test reports and their captures are in the repo `odofad/test-evidence`, under `MagPlay/docs/tests/`, at the same names the documents here cite
- `audits/` — code audits and reviews

`PLAN.md` at the repo root remains the source of truth for behaviour and decisions; the protocol's text is `protocol.md`, which PLAN §4 points to.
