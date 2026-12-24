#!/usr/bin/env bash
# Hostile host lines against the real binary, headless (the audit of 24 December 2026):
# every case is answered and none ends MagPlay. tests/hostile-lines.py has the cases.
#
#   tests/hostile-lines.sh
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --offline --quiet -p magplay
python3 -I tests/hostile-lines.py target/debug/magplay fixtures/out
