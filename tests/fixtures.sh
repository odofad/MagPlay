#!/usr/bin/env bash
# Makes the test clips when they are missing or old, and checks them against their manifest
# (tests/fixtures/check.py).
#
#   tests/fixtures.sh make    only make them, if needed
#   tests/fixtures.sh short   and check the fast suite's clips
#   tests/fixtures.sh full    and check every clip, then make them all a second time: the
#                             files must be the same, byte for byte
set -euo pipefail
export LC_ALL=C.UTF-8
cd "$(dirname "$0")/.."
mode="${1:-short}"
case "$mode" in make|short|full) ;; *) echo "usage: tests/fixtures.sh [make|short|full]" >&2; exit 2 ;; esac
fixtures/make.sh --if-needed
case "$mode" in
  short) python3 -I tests/fixtures/check.py fixtures/out short ;;
  full)
    python3 -I tests/fixtures/check.py fixtures/out
    again=$(mktemp -d "${TMPDIR:-/tmp}/magplay-fixtures-XXXXXX")
    trap 'rm -rf "$again"' EXIT
    fixtures/make.sh --to "$again/out" >/dev/null
    # The manifest holds every file's sha256.
    diff fixtures/out/manifest.txt "$again/out/manifest.txt" || { echo "fixtures: a second run made other files" >&2; exit 1; }
    echo "fixtures: a second run makes the same files" ;;
esac
