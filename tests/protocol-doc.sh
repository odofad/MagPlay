#!/usr/bin/env bash
# docs/protocol.md and the contract transcripts agree (build plan M5.4): every example in
# the doc is a line of the transcript it names, and every command, event and error code is
# in some transcript.
#
#   tests/protocol-doc.sh
set -euo pipefail
cd "$(dirname "$0")/.."
python3 -I tests/protocol-doc.py docs/protocol.md tests/contract crates/magplay-core/src/command/mod.rs
