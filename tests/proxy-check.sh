#!/usr/bin/env bash
# The proxy sheet's line makes a proxy the checker passes, and the checker fails a clip
# that breaks a rule (docs/proxy-spec.md). Needs ffmpeg and ffprobe.
#
#   tests/proxy-check.sh
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
src=fixtures/out/25-g250.mp4
[ -f "$src" ] || { echo "proxy-check.sh: $src is missing; run fixtures/make.sh" >&2; exit 1; }

# The line, lifted from the sheet's ```sh proxy-320p block so the two cannot drift.
awk '/^```sh proxy-320p$/ {on=1; next} /^```$/ {on=0} on' docs/proxy-spec.md > "$work/line.sh"
[ -s "$work/line.sh" ] || { echo "proxy-check.sh: no proxy-320p block in docs/proxy-spec.md" >&2; exit 1; }

# A source shaped like a camera file: one stereo and one mono stream, and a timecode.
ffmpeg -v error -y -i "$src" -map 0:v -map 0:a -map 0:a -c:v copy -c:a aac -ac:a:1 1 \
  -timecode 01:00:00:00 "$work/source.mp4"
IN="$work/source.mp4" OUT="$work/proxy.mp4" N=25 TC=01:00:00:00 bash -euo pipefail "$work/line.sh" 2>"$work/ffmpeg.err" \
  || { cat "$work/ffmpeg.err"; echo "proxy-check.sh: the sheet's line failed" >&2; exit 1; }

out=$(python3 -I tests/proxy-check.py "$work/proxy.mp4") || { echo "$out"; echo "proxy-check.sh: the sheet's own proxy fails its rules" >&2; exit 1; }
grep -q "^ok   T1 .*timecode 01:00:00:00" <<<"$out" || { echo "$out"; echo "proxy-check.sh: the timecode was not carried" >&2; exit 1; }
grep -q "^ok   A1 .*3 mono AAC streams" <<<"$out" || { echo "$out"; echo "proxy-check.sh: expected three mono streams" >&2; exit 1; }

# A long GOP and a stereo stream fail, and nothing else does.
if out=$(python3 -I tests/proxy-check.py "$src"); then echo "$out"; echo "proxy-check.sh: $src should fail" >&2; exit 1; fi
fails=$(grep '^FAIL' <<<"$out" | awk '{print $2}' | sort | tr '\n' ' ')
[ "$fails" = "A1 V6 " ] || { echo "$out"; echo "proxy-check.sh: expected A1 and V6 to fail, got: $fails" >&2; exit 1; }
echo "proxy-check.sh: the sheet's line and checker agree"
