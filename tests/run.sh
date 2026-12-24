#!/usr/bin/env bash
# The test entry point (coding rulebook §7, testing guidelines §9).
#
#   tests/run.sh fast   before every commit: formatting, Clippy, the fixtures' short set, the
#                       tests, the contract transcripts, the compliance measure, the
#                       third-party list
#   tests/run.sh full   before every push, and at the end of a milestone: fast, every fixture,
#                       the window in a headless sway (where sway is installed), and a
#                       release build
#   tests/run.sh push   what tests/hooks/pre-push runs: formatting, Clippy, the tests, the
#                       compliance measure
#
# Builds offline with Cargo.lock as it is, and with Ubuntu 26.04's Rust, as the PPA does.
# A part whose step in docs/build-plan.md is not built yet is named at the end, never
# left out in silence.
set -euo pipefail
export LC_ALL=C.UTF-8
RUST=1.93
cd "$(dirname "$0")/.."
mode="${1:-fast}"
case "$mode" in fast|full|push) ;; *) echo "usage: tests/run.sh [fast|full|push]" >&2; exit 2 ;; esac
missing=()
step() { printf '\n==== %s\n' "$*"; }
# part <step that builds it> <name> <script>: run a part, or note that it is not built yet.
part() {
  if [ -e "$3" ]; then step "$2"; "$3"; else missing+=("$2 ($1)"); fi
}

SECONDS=0
step "Rust $RUST"
version=$(rustc --version)
echo "$version"
case "$version" in
  "rustc $RUST."*) ;;
  *) echo "run.sh: needs Rust $RUST, Ubuntu 26.04's own (coding rulebook §1)" >&2; exit 1 ;;
esac
# The quick ones first: they fail in seconds.
step "formatting"; cargo fmt --check
step "compliance"; tests/compliance.sh
step "Clippy"; cargo clippy --all-targets --locked --offline --quiet -- -D warnings
step "fixtures"
case "$mode" in fast) tests/fixtures.sh short ;; full) tests/fixtures.sh full ;; push) tests/fixtures.sh make ;; esac
step "tests"
# `timeout` keeps a hung player from hanging the suite (testing guidelines §6). The build is
# done first, outside the limit: on a slow disk it takes minutes.
cargo test --locked --offline --quiet --no-run
out=$(timeout 300 cargo test --locked --offline --quiet 2>&1) || { echo "$out"; echo "run.sh: the tests failed, or ran over 300 s" >&2; exit 1; }
awk '/^test result/ {passed += $4; ignored += $8} END {printf "%d passed, %d ignored\n", passed, ignored}' <<<"$out"
if [ "$mode" != push ]; then
  part M1.6 "contract transcripts" tests/contract/run.sh
  part M0.9 "third-party list" tests/third-party.sh
  part M5.3 "manual page" tests/man.sh
  part M5.4 "the protocol document" tests/protocol-doc.sh
  part M5.6 "the proxy sheet" tests/proxy-check.sh
  part audit "hostile host lines" tests/hostile-lines.sh
fi
if [ "$mode" = full ]; then
  if command -v sway >/dev/null; then
    part M1.7 "the window in a headless sway" tests/view/sway.sh
  else
    missing+=("the window in a headless sway (sway is not installed; CI runs it as its own step)")
  fi
  step "release build"; cargo build --release --locked --offline --quiet
  if command -v dpkg-buildpackage >/dev/null; then
    part M5.1 "the package" tests/debian.sh
  else
    missing+=("the package (dpkg-buildpackage is not installed)")
  fi
fi
if [ "${#missing[@]}" -gt 0 ]; then
  printf '\nNot built yet, or not run here:\n'; printf '  %s\n' "${missing[@]}"
fi
printf '\nALL %s CHECKS PASSED in %s s\n' "${mode^^}" "$SECONDS"
