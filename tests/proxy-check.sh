#!/usr/bin/env bash
# The proxy sheet's line makes a proxy the checker passes, square-pixel and anamorphic
# sources alike, and the checker fails a clip that breaks a rule (docs/proxy-spec.md).
# Needs ffmpeg and ffprobe.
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

fail() { echo "$1"; echo "proxy-check.sh: $2" >&2; exit 1; }
encode() { IN="$1" OUT="$2" RATE=25 N=25 TC=01:00:00:00 bash -euo pipefail "$work/line.sh" 2>"$work/ffmpeg.err" || fail "$(cat "$work/ffmpeg.err")" "the sheet's line failed on $1"; }

# A source shaped like a camera file: one stereo and one mono stream, and a timecode.
ffmpeg -v error -y -i "$src" -map 0:v -map 0:a -map 0:a -c:v copy -c:a aac -ac:a:1 1 \
  -timecode 01:00:00:00 "$work/source.mp4"
encode "$work/source.mp4" "$work/proxy.mp4"
out=$(python3 -I tests/proxy-check.py --source "$work/source.mp4" "$work/proxy.mp4") || fail "$out" "the sheet's own proxy fails its rules"
grep -q "^ok   T1 .*timecode 01:00:00:00" <<<"$out" || fail "$out" "the timecode was not carried"
grep -q "^ok   A1 .*3 mono AAC streams" <<<"$out" || fail "$out" "expected three mono streams"
grep -q "^ok   V7s .*300 frames, the source 300$" <<<"$out" || fail "$out" "expected the source's frame count"

# An anamorphic source (1440x1080 with 4:3 pixels, shown 16:9, as HDV): the proxy is 568x320.
ffmpeg -v error -y -i "$src" -map 0:v -map 0:a -map 0:a -vf "scale=1440:1080,setsar=4/3" -c:v libx264 -preset ultrafast -crf 30 \
  -c:a aac -ac:a:1 1 -t 2 "$work/anamorphic.mp4"
encode "$work/anamorphic.mp4" "$work/wide.mp4"
out=$(python3 -I tests/proxy-check.py --source "$work/anamorphic.mp4" "$work/wide.mp4") || fail "$out" "the anamorphic proxy fails its rules"
grep -q "^ok   V3s .*568x320" <<<"$out" || fail "$out" "expected 568x320 for an anamorphic source"
# The stored shape with square pixels (the sheet's first draft) fails V3s.
ffmpeg -v error -y -i "$work/anamorphic.mp4" -map 0:v -vf "scale=-2:320,setsar=1" -c:v libx264 -preset ultrafast -g 25 \
  -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -an "$work/squeezed.mp4"
if out=$(python3 -I tests/proxy-check.py --source "$work/anamorphic.mp4" "$work/squeezed.mp4"); then fail "$out" "a squeezed proxy should fail"; fi
grep -q "^FAIL V3s .*426x320" <<<"$out" || fail "$out" "expected V3s to fail at 426x320"

# An HQ proxy is H.264 or HEVC, whichever the project chose; ten-bit H.264 is not one.
for codec in "libx264 yuv420p" "libx265 yuv420p" "libx265 yuv420p10le"; do
  read -r enc pix <<<"$codec"
  x265=(); [ "$enc" = libx265 ] && x265=(-x265-params log-level=error:open-gop=0)
  ffmpeg -v error -y -i "$src" -map 0:v -t 2 -c:v "$enc" -preset ultrafast -pix_fmt "$pix" -g 25 "${x265[@]}" \
    -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv "$work/hq.mp4"
  out=$(python3 -I tests/proxy-check.py --type hq "$work/hq.mp4") || true
  grep -q "^ok   V1 " <<<"$out" || fail "$out" "expected V1 to pass an HQ proxy of $codec"
done
ffmpeg -v error -y -i "$src" -map 0:v -t 1 -c:v libx264 -preset ultrafast -pix_fmt yuv420p10le -g 25 "$work/hq10.mp4"
if out=$(python3 -I tests/proxy-check.py --type hq "$work/hq10.mp4"); then fail "$out" "ten-bit H.264 should fail"; fi
grep -q "^FAIL V1 " <<<"$out" || fail "$out" "expected V1 to fail ten-bit H.264"

# A long GOP and a stereo stream fail, and nothing else does.
if out=$(python3 -I tests/proxy-check.py "$src"); then fail "$out" "$src should fail"; fi
fails=$(grep '^FAIL' <<<"$out" | awk '{print $2}' | sort | tr '\n' ' ')
[ "$fails" = "A1 V6 " ] || fail "$out" "expected A1 and V6 to fail, got: $fails"
echo "proxy-check.sh: the sheet's line and checker agree"
