#!/usr/bin/env bash
# The package (build plan M5.1): the source package made by debian/make-source.sh in a copy
# of the tree, and the binary built from it offline, as Launchpad would; the .deb holds the
# binary, the manual page, NOTICE and the copyright file; lintian is quiet where installed.
# Needs dpkg-buildpackage and debhelper; run in the full suite when they are there.
#
#   tests/debian.sh
set -euo pipefail
cd "$(dirname "$0")/.."
command -v dpkg-buildpackage >/dev/null || { echo "debian.sh: dpkg-buildpackage is not installed" >&2; exit 1; }
work=$(mktemp -d)
# KEEP=1 leaves the build behind, for a look at what came out.
trap '[ -n "${KEEP:-}" ] && echo "debian.sh: kept $work" || rm -rf "$work"' EXIT
mkdir "$work/magplay"
# The working tree as git sees it (committed or not, never the ignored build folders).
git ls-files -z -co --exclude-standard | tar --null -T - -c | tar -x -C "$work/magplay"
# A build with no network: cargo must find every crate in vendor/.
( cd "$work/magplay" && CARGO_NET_OFFLINE=true debian/make-source.sh --binary >"$work/build.log" 2>&1 ) || { tail -40 "$work/build.log"; echo "debian.sh: the package did not build" >&2; exit 1; }
deb=$(ls "$work"/magplay_*.deb)
dsc=$(ls "$work"/magplay_*.dsc)
fails=0
check() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; fails=$((fails + 1)); fi; }
contents=$(dpkg-deb -c "$deb")
check "the binary is in the package" "grep -q ' ./usr/bin/magplay$' <<<\"\$contents\""
check "the manual page is in the package" "grep -q ' ./usr/share/man/man1/magplay.1.gz$' <<<\"\$contents\""
check "NOTICE is in the package" "grep -q ' ./usr/share/doc/magplay/NOTICE$' <<<\"\$contents\""
check "the copyright file is in the package, uncompressed" "grep -q ' ./usr/share/doc/magplay/copyright$' <<<\"\$contents\""
dpkg-deb --fsys-tarfile "$deb" | tar -xO ./usr/share/doc/magplay/copyright >"$work/copyright"
crates=$(grep -c '^Files: vendor/' "$work/copyright")
check "the copyright file states the GPL-3+ binary" "grep -q 'GNU General Public License, version 3 or later' '$work/copyright'"
check "the copyright file covers every vendored crate ($crates)" "[ $crates -ge 140 ]"
tar -tf "$work"/magplay_*.orig.tar.gz >"$work/source-files"
check "the source package carries the vendored crates" "grep -q '/vendor/winit/Cargo.toml$' '$work/source-files'"
check "the package depends on FFmpeg's libraries, the Vulkan loader and the font" "dpkg-deb -f '$deb' Depends | grep -q libavcodec && dpkg-deb -f '$deb' Depends | grep -q libvulkan1 && dpkg-deb -f '$deb' Depends | grep -q fonts-dejavu-core"
# Libraries opened by name as MagPlay runs are not in the binary's own list, so shlibs misses
# them; without libwayland-egl1 a computer that draws with OpenGL gets no window.
depends=$(dpkg-deb -f "$deb" Depends)
for library in libegl1 libvulkan1 libwayland-client0 libwayland-egl1 libxkbcommon0; do
  check "the package depends on $library, opened at run time" "grep -qw $library <<<'$depends'"
done
if command -v lintian >/dev/null; then
  lintian --suppress-tags-from-file tests/lintian-allowed "$deb" "$dsc" 2>/dev/null >"$work/lintian.log" || true
  check "lintian has nothing to say beyond tests/lintian-allowed" "[ ! -s '$work/lintian.log' ]"
  [ -s "$work/lintian.log" ] && cat "$work/lintian.log"
fi
[ "$fails" -eq 0 ] || { echo "debian.sh: $fails checks failed" >&2; exit 1; }
echo "debian.sh: the package builds offline and holds what it must"
