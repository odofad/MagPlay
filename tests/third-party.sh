#!/usr/bin/env bash
# The crates MagPlay is built from, with their licences, for the package's copyright file:
# share/third-party.txt (`magplay-third-party/1`). Coding rulebook §11.
#
#   tests/third-party.sh           check that share/third-party.txt matches Cargo.lock
#   tests/third-party.sh --update  write it again (after a dependency change)
#
# Read offline from `cargo metadata` (Cargo.lock and the local crate cache), for Linux on
# x86_64; every crate in the build, build-time ones included.
set -euo pipefail
export LC_ALL=C.UTF-8
cd "$(dirname "$0")/.."
FILE=share/third-party.txt
case "${1:-}" in ""|--update) ;; *) echo "usage: tests/third-party.sh [--update]" >&2; exit 2 ;; esac
new=$(cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu | python3 -I -c '
import json, sys
d = json.load(sys.stdin)
used = {n["id"] for n in d["resolve"]["nodes"]} - set(d["workspace_members"])
rows = sorted((p["name"], p["version"], p.get("license")) for p in d["packages"] if p["id"] in used)
unknown = [f"{name} {version}" for name, version, licence in rows if not licence]
if unknown:
    sys.exit("third-party: no licence given, look at the source: " + ", ".join(unknown))
print("format: magplay-third-party/1")
print("# The crates MagPlay is built from: name, version, licence (SPDX).")
print("# Written by tests/third-party.sh from Cargo.lock; do not edit by hand.")
for row in rows:
    print(*row)
')
if [ "${1:-}" = "--update" ]; then
  mkdir -p share
  printf '%s\n' "$new" > "$FILE"
elif ! diff -u "$FILE" <(printf '%s\n' "$new"); then
  echo "third-party: $FILE does not match Cargo.lock: tests/third-party.sh --update" >&2
  exit 1
fi
echo "third-party: $(grep -vc '^#\|^format:' "$FILE") crates in $FILE, as Cargo.lock"
