#!/usr/bin/env bash
# Makes the source package Launchpad builds from (build plan M5.1): vendors every crate
# into vendor/ (offline, from the local crate cache), writes debian/copyright from them,
# and runs dpkg-buildpackage for the source alone. The PPA upload is the owner's (M5.2).
#
#   debian/make-source.sh            the source package, in the parent folder
#   debian/make-source.sh --binary   and the .deb too (needs the build dependencies)
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in ""|--binary) ;; *) echo "usage: debian/make-source.sh [--binary]" >&2; exit 2 ;; esac
rm -rf vendor
cargo vendor --locked --offline vendor >/dev/null
# dpkg-source and dh_clean treat *.orig as leftovers and drop them, and a source package
# carries no prebuilt binaries (lintian): both go out of each crate and of its checksum
# file, so cargo does not miss them.
python3 -I - <<'PY'
import json, pathlib
for crate in pathlib.Path("vendor").iterdir():
    checksums = crate / ".cargo-checksum.json"
    if not checksums.exists():
        continue
    data = json.loads(checksums.read_text())
    for name in list(data["files"]):
        if name == "Cargo.toml.orig" or name.endswith((".dll", ".exe", ".lib", ".so", ".dylib")):
            (crate / name).unlink(missing_ok=True)
            del data["files"][name]
    checksums.write_text(json.dumps(data))
PY
python3 -I debian/make-copyright.py share/third-party.txt vendor > debian/copyright
if [ "${1:-}" = "--binary" ]; then
  dpkg-buildpackage -us -uc
else
  dpkg-buildpackage -us -uc -S
fi
