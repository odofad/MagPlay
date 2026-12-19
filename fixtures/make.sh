#!/usr/bin/env bash
# Makes the test clips into fixtures/out/ (testing guidelines §5). Never commit what it makes.
#
#   fixtures/make.sh              make every clip and fixtures/out/manifest.txt
#   fixtures/make.sh --if-needed  only when they are missing or older than these scripts
#   fixtures/make.sh --to <dir>   make them in another, new folder
#
# fixtures/make.py has the list of clips and how each one is drawn.
set -euo pipefail
export LC_ALL=C.UTF-8
HERE="$(cd "$(dirname "$0")" && pwd)"
out="$HERE/out"
case "${1:-}" in
  "") ;;
  --if-needed)
    m="$out/manifest.txt"
    if [ -e "$m" ] && [ "$m" -nt "$HERE/make.sh" ] && [ "$m" -nt "$HERE/make.py" ]; then exit 0; fi ;;
  --to) out="${2:?usage: fixtures/make.sh [--if-needed | --to <dir>]}" ;;
  *) echo "usage: fixtures/make.sh [--if-needed | --to <dir>]" >&2; exit 2 ;;
esac
exec python3 -I "$HERE/make.py" "$out"
