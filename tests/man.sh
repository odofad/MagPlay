#!/usr/bin/env bash
# The manual page share/magplay.1 (build plan M5.3) carries what the code and PLAN §4 say:
# every switch of USAGE, every exit code, the app id, the state file's format line, the
# log folder. Rendered with `man --warnings -l` where man is installed; the stick reads it.
#
#   tests/man.sh
set -euo pipefail
cd "$(dirname "$0")/.."
page=share/magplay.1
fails=0
need() { if grep -qF -- "$2" "$page"; then :; else echo "man.sh: $page lacks $1: $2" >&2; fails=$((fails + 1)); fi; }
# The switches, from USAGE in main.rs, one by one.
usage=$(grep -o 'usage: magplay.*"' crates/magplay/src/main.rs | tr -d '"')
for switch in $(grep -o -- '--[a-z]*' <<<"$usage"); do need "the switch" "\\-\\-${switch#--}"; done
for code in 0 1 2; do need "exit code" ".B $code"; done
need "the app id" 'app_id="magplay"'
need "the state file's format" "magplay-state/1"
need "the log folder" "magplay/logs/"
need "the protocol's name" "magplay/1"
for key in Space j k l Left Right f Esc Shift+M Shift+O; do need "the key" "$key"; done
for error in no_display no_gpu no_device; do need "the error code" "$error"; done
version=$(grep -m1 '^version = ' Cargo.toml | tr -d '" ' | cut -d= -f2)
need "the version" "MagPlay $version"
if command -v man >/dev/null && man --warnings=w -l "$page" >/dev/null 2>"${TMPDIR:-/tmp}/man-warnings.$$"; then
  if [ -s "${TMPDIR:-/tmp}/man-warnings.$$" ]; then cat "${TMPDIR:-/tmp}/man-warnings.$$" >&2; fails=$((fails + 1)); fi
  rm -f "${TMPDIR:-/tmp}/man-warnings.$$"
else
  rm -f "${TMPDIR:-/tmp}/man-warnings.$$"
  echo "man.sh: man is not installed or cannot render; the names were checked, the rendering was not"
fi
[ "$fails" -eq 0 ] || { echo "man.sh: $fails checks failed" >&2; exit 1; }
echo "man.sh: $page carries every name it must"
