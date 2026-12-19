# Licence review: MagPlay, Magvault and the shared PPA

**Status.** This is research, not legal advice. Written 19 December 2026 for the owner, Painted Dog TV (Pty) Ltd. **Bottom line:** MagPlay's own source can stay Apache-2.0. Its packaged binary, linked against Ubuntu's GPL build of FFmpeg, should be offered as a whole under GPL version 3 or later. Publishing the source package on Launchpad covers the source obligation, as long as the crates are vendored in it. One new snag needs the lawyer and one letter upstream. Ubuntu's `libavcodec62` also links `libzvbi`, and two of its files are GPL version 2 **only**. On the FSF's strict reading, that leaves no single GPL version that covers every part of MagPlay's running process.

This review corrects the earlier findings (`open-questions-20261219.md` §3) in one place: GPLv3 alone does not settle it, because of libzvbi (see F6 and Q1). Everything else in those findings holds.

---

## 1. Facts

Every fact below was checked against a primary source on 19 December 2026. Where the source is a Debian or Ubuntu package, it is the file inside the package in the Ubuntu 26.04 ("resolute") archive.

| # | Fact | Source |
|---|---|---|
| F1 | Ubuntu 26.04 ships FFmpeg as source package `ffmpeg` **7:8.0.1-3ubuntu2**, in **universe** (not main). It has no newer version in `resolute-updates` or `resolute-security` today. The binaries are `libavcodec62`, `libavformat62`, `libavutil60`, `libswresample6` and others. | https://archive.ubuntu.com/ubuntu/dists/resolute/universe/source/Sources.xz |
| F2 | Ubuntu's `debian/rules` builds two flavours. The **standard** flavour (`libavcodec62` and the others) uses `--enable-gpl` and **does not** use `--enable-version3`. A rules comment calls it "compatible with effective licensing of GPLv2+". It enables, among others, `--enable-libx264`, `--enable-libx265`, `--enable-libxvid`, `--enable-libzvbi`, `--enable-libdvdnav`, `--enable-libdvdread` and `--enable-libcdio`. The **extra** flavour (`libavcodec-extra62` and others, which `Provides:` and `Conflicts:` `libavcodec62`) adds `--enable-version3` plus opencore-AMR, vo-amrwbenc, aribb24, tesseract and libsmbclient. | `debian/rules` and `debian/control` in https://archive.ubuntu.com/ubuntu/pool/universe/f/ffmpeg/ffmpeg_8.0.1-3ubuntu2.debian.tar.xz |
| F3 | Ubuntu's `debian/copyright` for FFmpeg says that the default packages use some GPL files, "so the resulting binaries are licensed under GPL v2+". It says the extra flavour links Apache-2.0 libraries and so is "effectively licensed under the GPL v3+". | same tarball, `debian/copyright`, header `Comment` |
| F4 | The earlier fact holds. On 26.04, `libavcodec62` depends on `libx264-165`, `libx265-215` and `libxvidcore4`, and also on `libzvbi0t64`, `libaom3`, `libsvtav1enc2`, `librav1e0.8`, `libcodec2-1.2`, `librsvg2-2` and others. `libavformat62` depends on `libdvdnav4`, `libdvdread8t64`, `libbluray3`, `libgnutls30t64`, `libsrt1.5-gnutls`, `libzmq5`, `libssh-4` and others. `libavutil60` depends on `libdrm2`, `libva*`, `libvdpau1`, `libvpl2` and OpenCL. `libswresample6` depends on `libsoxr0`. | https://archive.ubuntu.com/ubuntu/dists/resolute/universe/binary-amd64/Packages.xz |
| F5 | **x264, x265 and Xvid are GPL-2+** ("version 2 … or (at your option) any later version"). Each package's `copyright` file has `Files: *` / `License: GPL-2+`. x264's file also notes that a commercial licence is available. | `/usr/share/doc/*/copyright` in `libx264-165_0.165.3222+gitb35605ac-3build1`, `libx265-215_4.1-4`, `libxvidcore4_1.3.7-3` (resolute pool) |
| F6 | **libzvbi has GPL-2-only code inside the shared library.** In zvbi 0.2.44, `src/pdc.c`, `src/pdc.h` and `src/packet-830.c` carry "GNU General Public License version 2 as published by the Free Software Foundation", with no "or later". Upstream's `COPYING.md` lists `src/*` as LGPL-2+, except these files, which it lists as `GPL-2`. Debian's `copyright` file says the same. They are built into `libzvbi.so.0` (`src/Makefile.am`), and the Ubuntu 26.04 library exports their functions, for example `vbi_decode_teletext_8302_pdc` and `vbi_decode_dvb_pdc_descriptor`. The copyright holder is Michael H. Schimek (2000–2004). Upstream `main` was unchanged at GitHub's stored copy of 27 September 2026. | `zvbi_0.2.44.orig.tar.gz` from https://archive.ubuntu.com/ubuntu/pool/universe/z/zvbi/ ; `nm -D` on `libzvbi0t64_0.2.44-1ubuntu2`; https://github.com/zapping-vbi/zvbi/blob/main/COPYING.md |
| F7 | Debian's own `libavcodec-extra62`, which Debian calls effectively GPL-3+ (F3), also depends on `libzvbi0t64`. The tension in F6 is therefore already inside Ubuntu's archive, not something MagPlay creates. | resolute `Packages.xz`, stanza `libavcodec-extra62` |
| F8 | On Ubuntu 24.04, `libavcodec60` (7:6.1.1-3ubuntu5) depends on x264, x265, Xvid and libzvbi too. This matches the earlier `ffmpeg -version` observation (`--enable-gpl`, `--enable-libx264`, no `--enable-version3`). | https://archive.ubuntu.com/ubuntu/dists/noble/universe/binary-amd64/Packages.xz |
| F9 | Inside FFmpeg itself, the GPL files in the decoding libraries are few, for example `libavcodec/x86/flac_dsp_gpl.asm` and the aarch64 AC-3 DSP. The native H.264 and HEVC **decoders** are not GPL; only their `tests/checkasm` files are. | FFmpeg `debian/copyright`, `Files:` stanza with `License: GPL-2+` |
| F10 | FFmpeg: "licensed under the … LGPL version 2.1 or later". FFmpeg has optional GPL parts, and "If those parts get used the GPL applies to all of FFmpeg". FFmpeg's LGPL checklist asks distributors to link dynamically and distribute FFmpeg's source. On patents, FFmpeg says it does not know and warns about MPEG LA. | https://ffmpeg.org/legal.html |
| F11 | FSF: Apache-2.0 is compatible with GPLv3 but "not compatible with GPL version 2". GPLv2 alone is not compatible with GPLv3. "Version 2 or later" code is compatible with GPLv3. The FSF lists these as GPL-compatible: LGPLv2.1, Expat/MIT, X11, Modified and FreeBSD (BSD-3/BSD-2), Clear BSD, ISC, zlib, Boost, Unicode (all versions), WTFPL, CC0 and Unlicense. MPL-2.0 is indirectly compatible (MPL §3.3). | https://www.gnu.org/licenses/license-list.en.html (#apache2, #GPLv2, #MPL-2.0, #Unicode, #CC0, #boost, #ISC, #ZLib, #Unlicense, #WTFPL, #Expat, #ModifiedBSD, #FreeBSD, #clearbsd, #LGPLv2.1, #X11License); https://www.gnu.org/licenses/gpl-faq.html#v2v3Compatibility |
| F12 | FSF: linking a GPL work "statically or dynamically" with other modules makes a combined work (#GPLStaticVsDynamic). A program that links a GPL library must be under the GPL or a GPL-compatible licence (#IfLibraryIsGPL). Pipes, sockets, command-line arguments and exec are normally used between separate programs, unless the communication is intimate (#MereAggregation). | https://www.gnu.org/licenses/gpl-faq.html |
| F13 | GPLv3 §1 says Corresponding Source excludes **System Libraries**. A System Library is something that is part of the normal packaging of a Major Component (kernel, window system, compiler) and serves only to enable use with it, or that implements a Standard Interface. Corresponding Source *includes* the source of "shared libraries and dynamically linked subprograms that the work is specifically designed to require". Under §6(d), you may offer the object code from a designated place, with the source from the same place or another server (yours or a third party's), with "clear directions"; you "remain obligated" to keep it available. §5: placing a work in an aggregate does not extend the GPL to the other parts. | https://www.gnu.org/licenses/gpl-3.0.html (text checked against `/usr/share/common-licenses/GPL-3`, which is identical) |
| F14 | GPLv2 §3 has a similar exception for things "normally distributed … with the major components … of the operating system", "unless that component itself accompanies the executable". Offering the source from the same place as the binary counts as distributing it. | https://www.gnu.org/licenses/old-licenses/gpl-2.0.html |
| F15 | Apache-2.0 §4 says recipients get a copy of the licence (a), changes are marked (b), notices are kept (c), and the NOTICE file's attribution notices are reproduced (d), in a NOTICE file, in the documentation or in the program's display. The last paragraph of §4 allows "additional or different license terms" for a derivative work as a whole. ASF: Apache-2.0 code "can therefore be included in GPLv3 projects"; the FSF "has never considered" it compatible with GPLv2. | https://www.apache.org/licenses/LICENSE-2.0 ; https://www.apache.org/licenses/GPL-compatibility.html |
| F16 | Debian Policy §12.5: every package carries a verbatim copy of its licences in `/usr/share/doc/PACKAGE/copyright`, which must be uncompressed and not a symlink. Apache-2.0, GPL-2, GPL-3, LGPL-2.1, MPL-2.0 and CC0-1.0 are referred to in `/usr/share/common-licenses`; other licences (BSD, MIT, ISC, Zlib, etc.) are quoted in full. DEP-5 requires `Format:`. Each `Files:` paragraph needs `Files`, `Copyright` and `License`. Choices are written with `or`, conjunctions with `and`, and exceptions as `with … exception`. DEP-5 short names are its own, not SPDX. | https://www.debian.org/doc/debian-policy/ch-docs.html#copyright-information ; https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/ |
| F17 | Launchpad PPAs accept "Source packages only; pre-built binary uploads are rejected". PPA content must be under an OSI-approved, FSF-approved or DFSG-compliant licence (or approved by Canonical). Canonical may review but has no duty to. Users are told to check copyright messages themselves. | https://ubuntu.com/docs/launchpad/user/reference/packaging/ppas/ppa ; https://ubuntu.com/docs/launchpad/user/reference/launchpad-and-community/legal/launchpad-policies/ |
| F18 | Other libraries in MagPlay's process, from their 26.04 `copyright` files: `libasound2t64` 1.2.15.3 is **LGPL-2.1+**; `libvulkan1` 1.4.341.0 is **MIT / Apache-2.0**; `mesa-vulkan-drivers` and `libegl-mesa0` 26.0.3 are mainly MIT/BSD, with a few GPL-2/GPL-1+ files that are Linux uapi headers (`etnaviv_drm.h`, `sync_file.h`); `libwayland-client0`/`-cursor0` 1.24.0 are **X11 (MIT)**; `libxkbcommon0` is MIT; `libdrm2` is MIT (Expat) except the GPL-2 etnaviv uapi header. `fonts-dejavu-core` 2.37 is under the **Bitstream Vera** font licence (Debian packaging GPL-2+). | `/usr/share/doc/*/copyright` in the resolute pool `.deb`s |
| F19 | MagPlay's runtime crates (from `cargo tree -e normal` for x86_64 Linux) include these **Apache-2.0-only** crates: `ab_glyph`, `ab_glyph_rasterizer`, `codespan-reporting`, `cpal`, `owned_ttf_parser`, `spirv`, `winit`, plus `dpi` (Apache-2.0 AND MIT). Build-time only: `bindgen`, `clang-sys`, `cc`, `pkg-config`, `nom`, `regex*`, `aho-corasick`, `cexpr`, `glob`, `shlex`, etc. Proc macros (`serde_derive`, `thiserror-impl`, `zerocopy-derive`, `wayland-scanner`, etc.) and `proc-macro2`, `syn`, `quote`, `unicode-ident` run only at compile time. No crate ships an Apache `NOTICE` file. `cfg_aliases` has `NOTICES.md` (MIT, build-time only). `rustix`, `linux-raw-sys` and `unicode-width` have `COPYRIGHT` files restating their dual licences. `spirv` ships no licence file. | `/home/claude/magplay/share/third-party.txt`; crate sources in `~/.cargo/registry` |

---

## 2. Answers

### Q1. Is MagPlay's packaged binary a combined work under the GPL? Which version?

**Yes, on the FSF's reading, and the version is 3 (or later).** The reasoning:

1. MagPlay calls libavcodec, libavformat, libavutil and libswresample directly, through `ffmpeg-next`, and shares data structures with them (frames, packets, codec contexts). The FSF treats that as one combined work, whether linked statically or dynamically (F12).
2. Ubuntu's standard FFmpeg build is GPL-2+ as a whole, by FFmpeg's rule and by Debian's own statement (F2, F3, F10). Through libavcodec, x264, x265 and Xvid are GPL-2+ too (F5).
3. MagPlay's own code and seven runtime crates are Apache-2.0 only (F19). Apache-2.0 is compatible with GPLv3, not GPLv2 (F11, F15). Every GPL-2+ part allows GPLv3 ("or later"). So the combination can be distributed under **GPLv3**, and no other GPL version fits. Debian reaches the same result for its own extra flavour: Apache-2.0 libraries plus GPL-2+ FFmpeg give "effectively GPL v3+" (F3).
4. **The libzvbi snag.** `libavcodec62` links `libzvbi`, and `libzvbi.so.0` contains code under GPL version 2 only (F6). GPLv2-only and Apache-2.0 cannot share one licence: GPLv2 forbids the extra Apache terms, and GPLv3 is not open to the GPLv2-only files. On the FSF's whole-process reading, the running combination has no licence that fits every part.
   - **What makes this less serious in practice.** MagPlay does not link libzvbi itself; libavcodec does. MagPlay never calls teletext decoding. MagPlay's package distributes neither libavcodec nor libzvbi; Ubuntu does. Debian ships the same tension in its own `libavcodec-extra62` (F7).
   - **What makes it real.** The FSF does not draw its line at direct calls. GPLv3 also pulls in libraries a work is "specifically designed to require" (F13). A copyright holder could argue the point.
   - **The fix is cheap and sits outside MagPlay.** The rest of zvbi's `src/` is already LGPL-2+ (F6). If the copyright holder relicenses `pdc.*` and `packet-830.*` to GPL-2+ or LGPL-2+, the snag disappears for MagPlay, for Debian and for everyone else. A lawyer should judge the risk until then (Open item L2).
5. **The "system library" exceptions do not help here.** GPLv3 §1 and GPLv2 §3 are exceptions *for someone distributing a GPL program*. They say which libraries' source that distributor need not supply (F13, F14). They do not let a non-GPL program link a GPL library. In any case, libavcodec is not part of a Major Component (kernel, window system, compiler). It is a codec library in universe. It does not serve "only to enable use of the work" with such a component. Where the exception does matter is the other direction: once the binary is under GPLv3, glibc, Mesa, the Vulkan loader and the Wayland libraries plausibly count as System Libraries. MagPlay then need not supply their source. They are GPL-compatible anyway (Q3).
6. **The FSF view is not the only view.** Many lawyers argue that a program which only links a library dynamically, without shipping it, is not a derivative work of that library. No court has settled this in general, and nothing found here addresses South African law. The safe course is to follow the FSF's view, since it costs MagPlay almost nothing (Q2).

### Q2. Can MagPlay's source stay Apache-2.0? What must go with the binary?

**Yes, the source stays Apache-2.0.** Apache-2.0 lets a derivative work as a whole carry different terms (F15 §4, last paragraph). The ASF says Apache-2.0 code can go into GPLv3 works (F15). Painted Dog TV owns MagPlay's code, so nothing forces a relicence. Anyone may take MagPlay's source and use it under Apache-2.0 alone. Only the **binary, as linked**, carries GPLv3 terms.

**What must accompany the binary package** (`magplay_*.deb` from the PPA):

| What | Why | How |
|---|---|---|
| `/usr/share/doc/magplay/copyright` in DEP-5 format, uncompressed, not a symlink | Debian Policy §12.5 (F16); GPLv3 §4–6 notices; Apache-2.0 §4(a), §4(c) | One `Files:` stanza for MagPlay (Apache-2.0). One stanza per vendored crate (or grouped by identical licence) with its copyright line and licence. A header `Comment:` explaining the GPLv3 binary (wording below). |
| Licence texts | Apache-2.0 §4(a); GPLv3 §4; MIT/BSD/ISC/Zlib require their text | Refer to `/usr/share/common-licenses/Apache-2.0` and `/usr/share/common-licenses/GPL-3`. Quote MIT (Expat), BSD-2-clause, BSD-3-clause, ISC, Zlib, WTFPL and Unicode-3.0 in full in `debian/copyright` (F16). |
| MagPlay's `NOTICE` | Apache-2.0 §4(d) binds redistributors, not Painted Dog TV; shipping it is good practice and lets Debian-style redistributors comply | Install as `/usr/share/doc/magplay/NOTICE`. No crate has a NOTICE file to add (F19). Re-check this whenever `Cargo.lock` changes (`tests/third-party.sh` could look for `NOTICE*` files). |
| Source | GPLv3 §6(d) (F13) | Satisfied by the PPA if three conditions hold. (a) The source package contains **every vendored crate** and the build scripts, so the binary can be rebuilt from it alone. Launchpad builds offline, so this is needed anyway. Corresponding Source includes the statically linked crates. (b) The source stays in the PPA as long as the binary it built (expected, since Launchpad builds the binary from that upload, but not confirmed in its docs; see below). (c) A pointer to Ubuntu's `ffmpeg` source package in `debian/copyright`, as a conservative step for the "specifically designed to require" clause. MagPlay does not distribute FFmpeg; Canonical does, and Canonical carries FFmpeg's own source duty. |
| No further restrictions | GPLv3 §10, GPLv2 §6 | No terms of use, EULA or "non-commercial" wording anywhere in the package. |

**Does Launchpad publishing satisfy the source duty?** Yes, as far as can be judged. Launchpad builds only from uploaded source (F17). §6(d) accepts source "through the same place" (F13), and GPLv2 §3 says the same (F14). **Not verified:** that Launchpad keeps each PPA source package published for as long as its binary. The docs fetched do not say so. Check it after the first upload: `apt-get source magplay` with the PPA's `deb-src` line enabled must return the exact version of the binary.

### Q3. Is every crate and library compatible with GPLv3 distribution?

**Yes. Nothing in MagPlay's crate list blocks GPLv3.** The only blocker in the whole process is libzvbi's GPL-2-only part (Q1.4), which is not a crate.

**MagPlay's crates** (`share/third-party.txt`, 145 lines):

| Licence in the list | Crates | GPLv3 verdict | Care |
|---|---|---|---|
| Apache-2.0 only | ab_glyph, ab_glyph_rasterizer, clang-sys (build), codespan-reporting, cpal, owned_ttf_parser, spirv, winit | Compatible with v3, **not v2** (F11) | These, with MagPlay itself, are why the binary must be v3 and cannot be v2. `spirv` ships no licence file: take the copyright holders from its `Cargo.toml` and repository, and refer to Apache-2.0. |
| Apache-2.0 AND MIT | dpi | Compatible | Both notices are needed. |
| MIT OR Apache-2.0 (and variants), Apache-2.0/MIT | most | Compatible | Write `Expat or Apache-2.0` in DEP-5. Either works under GPLv3. |
| … WITH LLVM-exception OR Apache-2.0 OR MIT | rustix, linux-raw-sys | Compatible | Choose any; record all three. |
| MIT | alsa-sys, calloop, nom (build), quick-xml, slab, smithay-client-toolkit, tracing, wayland-*, xcursor, xkbcommon-dl, zmij, others | Compatible | Quote the text in full. |
| BSD-2-Clause OR Apache-2.0 OR MIT | zerocopy | Compatible | — |
| BSD-3-Clause | bindgen | Compatible | Build-time only; not in the binary. List it anyway, since it is in the source package. |
| ISC | libloading | Compatible | Quote in full. |
| Zlib (alone or as an option) | foldhash, bytemuck, glow, cursor-icon, raw-window-handle, xkeysym, macro_rules_attribute | Compatible | Quote in full where Zlib is the only licence (foldhash). |
| Unlicense OR MIT | memchr, aho-corasick (build) | Compatible | Choose MIT; record both. |
| (MIT OR Apache-2.0) AND Unicode-3.0 | unicode-ident | Compatible (FSF: Unicode, all versions) | Compile time only (dependency of proc-macro2). Record it anyway. |
| WTFPL | ffmpeg-next, ffmpeg-sys-next | Compatible (FSF #WTFPL) | DEP-5 has no short name; use `WTFPL-2` and quote the text. |
| MPL-2.0, CC0, BSL, "see its source" | none in MagPlay | — | — |

**System libraries in the process** (F18, F4):

| Library | Licence | GPLv3 verdict |
|---|---|---|
| FFmpeg 8.0.1 (standard) | GPL-2+ as built | Compatible |
| x264, x265, Xvid | GPL-2+ | Compatible |
| libdvdnav, libdvdread | GPL-2+; one dvdread pair "GPL-2 or GPL-3" | Compatible |
| **libzvbi 0.2.44** | LGPL-2+ with **GPL-2-only** `pdc.*`, `packet-830.*` | **Not compatible**: see Q1.4 |
| libasound2 (ALSA) | LGPL-2.1+ | Compatible |
| Vulkan loader | MIT / Apache-2.0 | Compatible (Apache-2.0 with v3) |
| Mesa, libdrm, libEGL | MIT/BSD mostly; GPL-2 uapi headers | Compatible in substance. The GPL-2 headers are kernel interface definitions, and they are graphics-stack System Libraries anyway. Low risk; mention to the lawyer. |
| Wayland client, cursor; xkbcommon | X11/MIT | Compatible |
| gnutls (library), libssh, libbluray, libsoxr, codec2, twolame, lame, gme, chromaprint | LGPL family | Compatible |
| libsrt, libzmq | MPL-2.0 (zmq also MIT/LGPL) | Compatible via MPL-2.0 §3.3 (F11) |
| aom, dav1d, rav1e, SVT-AV1, libvpx, opus, vorbis, theora, webp, jxl, openjpeg, openmpt, rist, rabbitmq, libva, vdpau, vpl, ocl-icd, snappy, speex, gsm, xml2, cairo, rsvg | BSD/MIT/ISC/Zlib/Apache-2.0/LGPL/MPL mixes | Compatible. AOM's codecs also carry a patent licence (see Q4). |
| DejaVu Sans Mono (font file read at runtime) | Bitstream Vera licence | Not part of the program's code. MagPlay reads it as data and does not ship it (`fonts-dejavu-core` is a dependency). No GPL question arises. **Not verified:** the FSF licence list pages fetched do not name the Bitstream Vera licence; Debian ships it in main as free. |

### Q4. x264 and x265 in the process when MagPlay never encodes

**For copyright, it changes nothing either way.** The GPL turns on what is linked and distributed, not on which functions are called (F12). x264, x265 and Xvid are part of why Ubuntu's libavcodec is GPL-2+. They are already counted in Q1, and they bring no duty beyond it. MagPlay does not distribute them; Ubuntu does. Not calling the encoders does not reduce the obligation; using them would not add one.

**Patents: a separate topic, for the owner to note only.** H.264/AVC and H.265/HEVC are covered by patent pools. Via LA and Access Advance each run an HEVC pool; FFmpeg's warning names MPEG LA, which ran the AVC pool (its current administrator was not checked here) (https://www.via-la.com/licensing/hevc ; https://accessadvance.com/faq/). FFmpeg itself warns about MPEG LA (F10). Decoding with Ubuntu's libraries, which Ubuntu distributes, is the common case for Linux players. Whether Painted Dog TV needs anything for its own internal use in South Africa is a question for a patent adviser, not for this licence review. AV1 (aom, SVT-AV1) comes with the royalty-free AOM patent licence.

### Q5. Magvault

**No licence obligation from FFmpeg arises for Magvault's package.**

- Magvault starts `ffmpeg` and `ffprobe` as separate programs, with command-line arguments, pipes and JSON output. The FSF treats such programs as separate unless the exchange is intimate (F12, #MereAggregation). Reading ffprobe's JSON and passing a filter graph is ordinary use at arm's length.
- A `Depends: ffmpeg` in `debian/control` distributes nothing. Ubuntu distributes FFmpeg and carries its source duty. The same holds for rsync (GPL-3), smartmontools, util-linux, OpenZFS (CDDL) and the other tools in `src/about.rs`.
- Magvault's own `debian/copyright` needs Apache-2.0 for Magvault and every vendored crate's licence. Its list has some licences MagPlay's does not, all of them fine: `MIT OR MPL-2.0` (termina; choose MIT), `Apache-2.0 OR BSL-1.0` (ryu), `MIT AND Unicode-DFS-2016` (wezterm-bidi, finl_unicode), `WTFPL` (terminfo), and Apache-2.0-only crates (approx; ar_archive_writer with LLVM exception). Magvault links the system `libsqlite3` (public domain).
- A small correction for the Magvault team, not a legal issue: `src/about.rs` lists FFmpeg as "LGPL-2.1+ or GPL". The program Magvault runs on Ubuntu is the GPL-2+ build (F2, F3). "GPL-2+ (Ubuntu's build)" would be exact.

### Q6. Ways to avoid GPL terms for the MagPlay binary

| Option | What it takes | What it costs | Verdict |
|---|---|---|---|
| **A. As planned** | Source Apache-2.0; binary offered under GPLv3+; say so in `debian/copyright`. Ask zvbi upstream to relicense two files. | Nothing in code. A letter. The binary's users get GPLv3 rights they would mostly have anyway, since the source is public. | **Recommended** |
| B. Own LGPL-only FFmpeg | Build FFmpeg without `--enable-gpl` and without libzvbi; ship it as a private library in the PPA (e.g. `libmagplay-ffmpeg`); keep it dynamically linked. | Native H.264/HEVC/ProRes decoders are LGPL, so decoding loses nothing (F9). But: contradicts PLAN §3 ("the system's FFmpeg"). Painted Dog TV becomes a distributor of FFmpeg, with FFmpeg's LGPL source duty (F10), and must track every FFmpeg security fix itself. Longer PPA builds, bigger packages, two FFmpegs on one machine. | Only if the lawyer finds option A unacceptable |
| C. Relicense MagPlay as GPLv3 | Change `LICENSE`, `NOTICE`, headers. | Loses permissive reuse of MagPlay's code. Does **not** fix libzvbi. Changes nothing about the binary's terms. | Not recommended |
| D. Out-of-process decoding | A GPL helper process decodes; MagPlay receives frames over a pipe or shared memory. | Large redesign of decoding and seeking, with a latency cost for a frame-accurate player. Frame buffers in shared memory with tight control flow may still be "intimate" in the FSF's words (F12), so the gain is uncertain. | Not recommended |
| E. Ask Debian/Ubuntu to drop libzvbi from libavcodec | A Debian bug. | Out of the owner's control; teletext subtitles would be lost for every Debian user. | Raise only as context alongside the upstream letter |

---

## 3. Recommendation to the owner

**Course of action: option A.** Keep MagPlay's source under Apache-2.0. Ship the binary package as a combined work offered under GPL version 3 or later. Before the first public upload, do two things: write to the zvbi copyright holder, and put the two open items in §4 to the lawyer.

**Now (before M5):**

1. **Write to zvbi upstream.** Ask Michael H. Schimek, copyright holder of `src/pdc.*` and `src/packet-830.*`, through the maintainer at https://github.com/zapping-vbi/zvbi, to relicense those files as LGPL-2+, like the rest of `src/`, or at least as GPL-2+. Mention that Debian's GPL-3+ `libavcodec-extra62` has the same conflict (F7). This is a message on the owner's behalf, so the owner sends it or approves it.
2. **README, licence section.** It is right as it stands for the source. Add one sentence (proposed; not applied by this review):
   > Binary packages link Ubuntu's FFmpeg, which is built under the GPL; a MagPlay binary package as a whole is therefore distributed under the GNU GPL version 3 or later. See `debian/copyright` in the package.
3. **PLAN.md decision note** (18 December 2026, Licence). Its sentence "FFmpeg's LGPL builds allow it" no longer describes the target. Proposed dated note (not applied): *"19 December 2026: licence review (`docs/audits/licence-review-20261219.md`): source stays Apache-2.0; the packaged binary, linked against Ubuntu's GPL-2+ FFmpeg, is offered as a whole under GPLv3+. Open: libzvbi's GPL-2-only files (letter upstream; lawyer). Owner decides after the lawyer's answer."* PLAN §10's FFmpeg point stays open until then.
4. `tests/third-party.sh` could also report any `NOTICE*` file in a crate, so that Apache §4(d) is not missed when a dependency adds one. This is optional.

**In M5 (packaging):**

- `debian/copyright` in DEP-5. Generate the crate stanzas from `share/third-party.txt` and translate SPDX names to DEP-5 short names (`MIT` → `Expat`, `BSD-3-Clause` → `BSD-3-clause`, `/` → `or`). Skeleton:

  ```
  Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
  Upstream-Name: MagPlay
  Upstream-Contact: Painted Dog TV (Pty) Ltd <contact address>
  Source: <public repository URL>
  Comment:
   MagPlay's own source code is licensed under the Apache License 2.0.
   The binary package links dynamically against Ubuntu's FFmpeg libraries
   (source package "ffmpeg"), which Ubuntu builds with --enable-gpl and
   distributes under GPL-2+. The magplay binary is therefore distributed,
   as a whole, under the GNU General Public License version 3 or (at your
   option) any later version. GPL version 2 does not apply because
   Apache-2.0 code is not compatible with it.
   .
   Corresponding source for this package is the source package in the same
   archive (apt-get source magplay). FFmpeg's source is Ubuntu's "ffmpeg"
   source package (apt-get source ffmpeg).

  Files: *
  Copyright: 2026 Painted Dog TV (Pty) Ltd
  License: Apache-2.0

  Files: vendor/winit/*
  Copyright: <from the crate>
  License: Apache-2.0

  Files: vendor/wgpu/*
  Copyright: <from the crate>
  License: Expat or Apache-2.0

  Files: vendor/ffmpeg-next/* vendor/ffmpeg-sys-next/*
  Copyright: <from the crate>
  License: WTFPL-2

  (… one stanza per crate or per group with identical licence …)

  License: Apache-2.0
   On Debian systems, the full text is in /usr/share/common-licenses/Apache-2.0.

  License: GPL-3+
   <standard GPL-3+ grant>
   On Debian systems, the full text is in /usr/share/common-licenses/GPL-3.

  License: Expat
   <full text>
  (… full texts of BSD-2-clause, BSD-3-clause, ISC, Zlib, WTFPL-2, Unicode-3.0 …)
  ```

  The `Copyright:` lines must come from each crate's own files, not from `Cargo.toml` alone. That is the one manual part of generating it.
- Install `NOTICE` as `/usr/share/doc/magplay/NOTICE`. `copyright` must be a real file in `/usr/share/doc/magplay/`.
- Vendor every crate in the source package. Launchpad builds offline, and GPLv3 Corresponding Source includes them.
- `Depends:` on Ubuntu's libraries (`libavcodec62 | libavcodec-extra62` as dpkg's shlibs produce), never a bundled copy.
- After the first upload, check `apt-get source magplay` against the PPA (Q2).
- Magvault's Phase 9 follows the same pattern, without the GPL comment (Q5).

---

## 4. Open items for a qualified lawyer (before the first public PPA upload)

- **L1.** Under South African copyright law, and under the law of the likely places of distribution (the PPA is worldwide), is a program that dynamically links a GPL library at runtime, without distributing it, a work "based on" that library? Does the answer change the recommendation to offer MagPlay's binary under GPLv3+?
- **L2.** libavcodec (GPL-2+) links libzvbi, which contains GPL-2-only code (F6). MagPlay links libavcodec but never libzvbi or its functions, and distributes neither. Does distributing the MagPlay binary infringe the libzvbi copyright holder's GPLv2 terms? If so, is a written relicensing of `pdc.*` and `packet-830.*` to GPL-2+ or LGPL-2+ by the copyright holder enough to cure it?
- **L3.** Is a source package published in the same Launchpad PPA, containing all vendored crates, plus a pointer to Ubuntu's `ffmpeg` source package, sufficient Corresponding Source under GPLv3 §1 and §6(d) for the MagPlay binary? Or must the PPA also carry a copy of FFmpeg's source?
- **L4.** Do the Mesa and libdrm GPL-2 kernel interface headers (`etnaviv_drm.h`, `sync_file.h`), and the GPL-2+ font licence wording in the DejaVu packaging, raise anything for a GPLv3 binary? (Expected: no.)
- **L5.** Is the proposed `debian/copyright` `Comment:` an accurate statement of the terms for the binary? Is it enough notice under GPLv3 §4–§5 and Apache-2.0 §4, with nothing else (such as an "about" screen) required?
- **L6.** Separate from copyright: does Painted Dog TV need any patent licence (AVC, HEVC) for its own internal use of a player that decodes through Ubuntu's FFmpeg, or for distributing that player in source and binary form? This one is for a patent adviser.

---

## 5. Could not verify

- **Debian unstable's** FFmpeg packaging. `salsa.debian.org` and `sources.debian.org` were not reachable from this session. Ubuntu's 8.0.1-3ubuntu2 packaging was read instead: it is a merge from Debian unstable (its changelog says so), with an i386-only rav1e change. To verify, compare `debian/rules` in Debian's current `ffmpeg` source package.
- That Launchpad keeps each PPA source package published as long as its binary. To verify, run `apt-get source` from the PPA after the first upload.
- The FSF's view of the Bitstream Vera font licence. It was not found in the parts of the licence list fetched. Debian ships it in main.
- Whether zvbi upstream has relicensing under way after 27 September 2026 (date of the stored GitHub copy). To verify, check `COPYING.md` and the issue tracker at https://github.com/zapping-vbi/zvbi.
- Patent pool terms (only the pools' existence is noted).

---

## 6. Sources

- Ubuntu 26.04 archive indexes: https://archive.ubuntu.com/ubuntu/dists/resolute/universe/source/Sources.xz , https://archive.ubuntu.com/ubuntu/dists/resolute/universe/binary-amd64/Packages.xz , https://archive.ubuntu.com/ubuntu/dists/resolute/main/binary-amd64/Packages.xz , https://archive.ubuntu.com/ubuntu/dists/resolute/Release
- Ubuntu 24.04 index: https://archive.ubuntu.com/ubuntu/dists/noble/universe/binary-amd64/Packages.xz
- Ubuntu FFmpeg packaging (`debian/rules`, `debian/control`, `debian/copyright`, `debian/changelog`): https://archive.ubuntu.com/ubuntu/pool/universe/f/ffmpeg/ffmpeg_8.0.1-3ubuntu2.debian.tar.xz
- zvbi source: https://archive.ubuntu.com/ubuntu/pool/universe/z/zvbi/zvbi_0.2.44.orig.tar.gz ; upstream licence file: https://github.com/zapping-vbi/zvbi/blob/main/COPYING.md
- Binary packages' `copyright` files (resolute pool, `https://archive.ubuntu.com/ubuntu/pool/…`): libx264-165, libx265-215, libxvidcore4, libzvbi0t64, libdvdnav4, libdvdread8t64, libasound2t64, libvulkan1, mesa-vulkan-drivers, libegl-mesa0, libegl1, libdrm2, libwayland-client0, libwayland-cursor0, libxkbcommon0, fonts-dejavu-core, and the other libavcodec/libavformat dependencies listed in F4
- FFmpeg legal page: https://ffmpeg.org/legal.html
- FSF licence list: https://www.gnu.org/licenses/license-list.en.html
- FSF GPL FAQ: https://www.gnu.org/licenses/gpl-faq.html (#GPLStaticVsDynamic, #IfLibraryIsGPL, #v2v3Compatibility, #SystemLibraryException, #MereAggregation, #GPLPlugins, #SourceAndBinaryOnDifferentSites)
- GPLv3: https://www.gnu.org/licenses/gpl-3.0.html ; GPLv2: https://www.gnu.org/licenses/old-licenses/gpl-2.0.html ; MPL-2.0 §3.3 (via `/usr/share/common-licenses/MPL-2.0`)
- Apache License 2.0: https://www.apache.org/licenses/LICENSE-2.0 ; ASF on GPL compatibility: https://www.apache.org/licenses/GPL-compatibility.html
- Debian Policy §12.5: https://www.debian.org/doc/debian-policy/ch-docs.html#copyright-information ; DEP-5: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
- Launchpad PPAs: https://ubuntu.com/docs/launchpad/user/reference/packaging/ppas/ppa ; Launchpad policies: https://ubuntu.com/docs/launchpad/user/reference/launchpad-and-community/legal/launchpad-policies/
- Patent pools (note only): https://www.via-la.com/licensing/hevc ; https://accessadvance.com/faq/
- Project files: `/home/claude/magplay/share/third-party.txt`, `LICENSE`, `NOTICE`, `README.md`, `PLAN.md`, `docs/audits/open-questions-20261219.md` §3; `/home/claude/odofad/magvault/share/third-party.txt`, `src/about.rs`, `docs/magplay-answers.md` Q22
