#!/usr/bin/env bash
# The contract transcripts (testing guidelines §7): the real binary, headless, driven by the
# lines in tests/contract/*.in and checked against the reference copies *.ref.
#
#   tests/contract/run.sh            check
#   tests/contract/run.sh --update   rewrite the reference copies; the commit names the
#                                    behaviour change (never edit a .ref by hand)
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --locked --offline --quiet -p magplay
python3 -I tests/contract/check.py target/debug/magplay fixtures/out tests/contract "$@"
