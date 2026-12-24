# MagPlay docs

What a host author and a packager need. The development documents (the plan with its decisions, the house rules, the build plan, the hardware test reports, the audits, the questions to Magvault) are on the `dev` branch's `docs/` and at its root.

- `protocol.md` — the protocol `magplay/1` for host authors: the commands, events, error and exit codes, each with an example from a contract transcript (`tests/contract/`)
- `host-guide.md` — how a host drives MagPlay and what it sees, as built: the behaviour around the protocol, step by step, with the test that checks each
- `proxy-spec.md` — what a proxy must be for MagPlay, rule by rule with the reason and the check, and the ffmpeg lines that meet it; `tests/proxy-check.py` checks a file
- `architecture.md` — the map of the code, and the Owners table: who owns each thing
- `formats.md` — every format MagPlay reads or writes, with its version and test
- `key-command-parity.md` — every window key and the protocol command it runs
- `glossary.md` — the terms used in the code and the docs
