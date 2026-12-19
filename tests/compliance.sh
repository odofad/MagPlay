#!/usr/bin/env bash
# The compliance measure (coding rulebook §1): counts the rulebook breaches that can be
# counted (tests/compliance/measure.py). Every count is zero and stays there.
#
#   tests/compliance.sh                   fail if any count is above zero, or if the baseline
#                                         does not name the measures there are
#   tests/compliance.sh --update          write the baseline (after adding a measure); refused
#                                         while any count is above zero
#   tests/compliance.sh --list <measure>  the places behind one count
#   tests/compliance.sh --explain         what each measure counts, and its rule
#
# It also runs the self-test (each measure finds a planted breach) and the Owners check
# (docs/architecture.md and the baseline name the same measures).
set -euo pipefail
export LC_ALL=C.UTF-8
REPO="$(cd "$(dirname "$0")/.." && pwd)"
CHECKS="$REPO/tests/compliance"
BASE="$REPO/tests/compliance-baseline.txt"
case "${1:-}" in
  --list|--explain) exec python3 -I "$CHECKS/measure.py" "$@" ;;
  ""|--update) ;;
  *) echo "usage: tests/compliance.sh [--update | --list <measure> | --explain]" >&2; exit 2 ;;
esac
python3 -I "$CHECKS/selftest.py"
now=$(python3 -I "$CHECKS/measure.py")
above=$(awk '$2 != 0' <<<"$now")
if [ -n "$above" ]; then
  echo "compliance: FAIL, these counts must be zero:"
  while read -r name count; do
    printf '  %s: %s\n' "$name" "$count"
    python3 -I "$CHECKS/measure.py" --list "$name" | sed 's/^/    /'
  done <<<"$above"
  exit 1
fi
if [ "${1:-}" = "--update" ]; then
  { echo "# Compliance baseline (tests/compliance.sh). Every count is zero and stays there."
    echo "$now"; } > "$BASE"
  echo "compliance: baseline written"
elif ! diff <(grep -v '^#' "$BASE") <(echo "$now"); then
  echo "compliance: FAIL, the baseline does not match the measures: tests/compliance.sh --update"
  exit 1
fi
python3 -I "$CHECKS/owners.py"
echo "compliance: all $(wc -l <<<"$now") counts are zero"
