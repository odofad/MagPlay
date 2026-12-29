#!/usr/bin/env bash
# Makes the source package on a computer without the package site's build tool (build plan
# M5.1), the way that tool does: the upstream tarball holds the tree and every crate, in
# vendor/ (offline, from the local crate cache), and debian/ comes beside it.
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
        if name.endswith((".orig", ".dll", ".exe", ".lib", ".so", ".dylib")):
            (crate / name).unlink(missing_ok=True)
            del data["files"][name]
    checksums.write_text(json.dumps(data))
PY
# Some crates carry files that only their owner may read.
chmod -R a+rX vendor
source=$(dpkg-parsechangelog -S Source)
version=$(dpkg-parsechangelog -S Version)
upstream=${version%-*}
tar --exclude=./debian --exclude=./target --exclude=./fixtures/out --exclude-vcs \
  --transform="s,^\.,$source-$upstream," -czf "../${source}_$upstream.orig.tar.gz" .
if [ "${1:-}" = "--binary" ]; then
  dpkg-buildpackage -us -uc
else
  dpkg-buildpackage -us -uc -S
fi
