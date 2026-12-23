#!/usr/bin/env python3
"""Writes debian/copyright in Debian's machine-readable format (DEP-5) from the crates
MagPlay is built from (build plan M5.1; PLAN §11, 19 December 2026; the licence review of
19 December 2026, `docs/audits/licence-review-20261219.md`).

    make-copyright.py THIRD_PARTY VENDOR > debian/copyright

THIRD_PARTY is share/third-party.txt (the crates in the Linux build, with their SPDX
licences); VENDOR the folder `cargo vendor` filled, which the source package carries whole.
Every vendored crate gets a Files stanza: its copyright holders from the copyright lines of
its licence files, else its authors from Cargo.toml; its licence as DEP-5 spells it. The
header's Comment states the terms of the binary package: GNU GPL version 3 or later, because
it links Ubuntu's FFmpeg. Apache-2.0 and GPL-3 refer to /usr/share/common-licenses; the
short licences are quoted in full.
"""

import re
import sys
import tomllib
from pathlib import Path

# SPDX identifiers, as the crates write them, to DEP-5 short names.
SPDX_TO_DEP5 = {
    "MIT": "Expat",
    "Apache-2.0": "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception": "Apache-2.0 with LLVM exception",
    "BSD-2-Clause": "BSD-2-clause",
    "BSD-3-Clause": "BSD-3-clause",
    "ISC": "ISC",
    "Zlib": "Zlib",
    "WTFPL": "WTFPL-2",
    "Unlicense": "Unlicense",
    "Unicode-3.0": "Unicode-3.0",
    "MPL-2.0": "MPL-2.0",
    "CC0-1.0": "CC0-1.0",
    "BSL-1.0": "BSL-1.0",
    "0BSD": "0BSD",
    "LGPL-2.1-or-later": "LGPL-2.1+",
}

COMMENT = """\
 MagPlay's own source is under the Apache License, Version 2.0, and may be used
 under that licence alone. This binary package links Ubuntu's FFmpeg libraries
 (libavcodec, libavformat, libavutil, libswresample), which Ubuntu builds with
 --enable-gpl, so they are distributed under the GNU General Public License
 version 2 or later; and MagPlay, with several of the crates it is built from,
 is under Apache-2.0, which is compatible with the GPL version 3 and not with
 version 2. The binary package as a whole is therefore distributed under the
 GNU General Public License, version 3 or later (GPL-3+): see
 /usr/share/common-licenses/GPL-3. Every crate it is built from is in the source
 package, under vendor/, which is the corresponding source. FFmpeg itself is not
 part of this package; its source is Ubuntu's ffmpeg source package."""

LICENCE_TEXTS = {
    "Apache-2.0": """\
 Licensed under the Apache License, Version 2.0 (the "License"); you may not
 use this file except in compliance with the License. You may obtain a copy of
 the License at
 .
     http://www.apache.org/licenses/LICENSE-2.0
 .
 Unless required by applicable law or agreed to in writing, software
 distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
 WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. See the
 License for the specific language governing permissions and limitations under
 the License.
 .
 On Debian systems, the complete text of the Apache License, Version 2.0 can be
 found in /usr/share/common-licenses/Apache-2.0.""",
    "Apache-2.0 with LLVM exception": """\
 Licensed under the Apache License, Version 2.0, with the LLVM exception: see
 /usr/share/common-licenses/Apache-2.0 for the licence, and the crate's own
 LICENSE-Apache-2.0_WITH_LLVM-exception file in the source package for the
 exception, which reads:
 .
 As an exception, if, as a result of your compiling your source code, portions
 of this Software are embedded into an Object form of such source code, you may
 redistribute such embedded portions in such Object form without complying with
 the conditions of Sections 4(a), 4(b) and 4(d) of the License.
 .
 In addition, if you combine or link compiled forms of this Software with
 software that is licensed under the GPLv2 ("Combined Software") and if a court
 of competent jurisdiction determines that the patent provision (Section 3), the
 indemnity provision (Section 9) or other Section of the License conflicts with
 the conditions of the GPLv2, you may retroactively and prospectively choose to
 deem waived or otherwise exclude such Section(s) of the License, but only in
 their entirety and only with respect to the Combined Software.""",
    "GPL-3+": """\
 This program is free software: you can redistribute it and/or modify it under
 the terms of the GNU General Public License as published by the Free Software
 Foundation, either version 3 of the License, or (at your option) any later
 version.
 .
 This program is distributed in the hope that it will be useful, but WITHOUT
 ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
 FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.
 .
 On Debian systems, the complete text of the GNU General Public License version
 3 can be found in /usr/share/common-licenses/GPL-3.""",
    "Expat": """\
 Permission is hereby granted, free of charge, to any person obtaining a copy
 of this software and associated documentation files (the "Software"), to deal
 in the Software without restriction, including without limitation the rights
 to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 copies of the Software, and to permit persons to whom the Software is
 furnished to do so, subject to the following conditions:
 .
 The above copyright notice and this permission notice shall be included in all
 copies or substantial portions of the Software.
 .
 THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 SOFTWARE.""",
    "BSD-2-clause": """\
 Redistribution and use in source and binary forms, with or without
 modification, are permitted provided that the following conditions are met:
 .
 1. Redistributions of source code must retain the above copyright notice, this
    list of conditions and the following disclaimer.
 .
 2. Redistributions in binary form must reproduce the above copyright notice,
    this list of conditions and the following disclaimer in the documentation
    and/or other materials provided with the distribution.
 .
 THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
 DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
 FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
 DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
 SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
 OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
 OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.""",
    "BSD-3-clause": """\
 Redistribution and use in source and binary forms, with or without
 modification, are permitted provided that the following conditions are met:
 .
 1. Redistributions of source code must retain the above copyright notice, this
    list of conditions and the following disclaimer.
 .
 2. Redistributions in binary form must reproduce the above copyright notice,
    this list of conditions and the following disclaimer in the documentation
    and/or other materials provided with the distribution.
 .
 3. Neither the name of the copyright holder nor the names of its contributors
    may be used to endorse or promote products derived from this software
    without specific prior written permission.
 .
 THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
 DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
 FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
 DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
 SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
 OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
 OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.""",
    "ISC": """\
 Permission to use, copy, modify, and/or distribute this software for any
 purpose with or without fee is hereby granted, provided that the above
 copyright notice and this permission notice appear in all copies.
 .
 THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
 REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY
 AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
 INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM
 LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR
 OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
 PERFORMANCE OF THIS SOFTWARE.""",
    "Zlib": """\
 This software is provided 'as-is', without any express or implied warranty. In
 no event will the authors be held liable for any damages arising from the use
 of this software.
 .
 Permission is granted to anyone to use this software for any purpose,
 including commercial applications, and to alter it and redistribute it freely,
 subject to the following restrictions:
 .
 1. The origin of this software must not be misrepresented; you must not claim
    that you wrote the original software. If you use this software in a
    product, an acknowledgment in the product documentation would be
    appreciated but is not required.
 2. Altered source versions must be plainly marked as such, and must not be
    misrepresented as being the original software.
 3. This notice may not be removed or altered from any source distribution.""",
    "WTFPL-2": """\
             DO WHAT THE FUCK YOU WANT TO PUBLIC LICENSE
                     Version 2, December 2004
 .
  Copyright (C) 2004 Sam Hocevar <sam@hocevar.net>
 .
  Everyone is permitted to copy and distribute verbatim or modified
  copies of this license document, and changing it is allowed as long
  as the name is changed.
 .
             DO WHAT THE FUCK YOU WANT TO PUBLIC LICENSE
    TERMS AND CONDITIONS FOR COPYING, DISTRIBUTION AND MODIFICATION
 .
   0. You just DO WHAT THE FUCK YOU WANT TO.""",
    "Unlicense": """\
 This is free and unencumbered software released into the public domain.
 .
 Anyone is free to copy, modify, publish, use, compile, sell, or distribute
 this software, either in source code form or as a compiled binary, for any
 purpose, commercial or non-commercial, and by any means.
 .
 In jurisdictions that recognize copyright laws, the author or authors of this
 software dedicate any and all copyright interest in the software to the public
 domain. We make this dedication for the benefit of the public at large and to
 the detriment of our heirs and successors. We intend this dedication to be an
 overt act of relinquishment in perpetuity of all present and future rights to
 this software under copyright law.
 .
 THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 AUTHORS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN
 ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
 WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 .
 For more information, please refer to <https://unlicense.org>""",
    "LGPL-2.1+": """\
 This library is free software; you can redistribute it and/or modify it under
 the terms of the GNU Lesser General Public License as published by the Free
 Software Foundation; either version 2.1 of the License, or (at your option)
 any later version.
 .
 On Debian systems, the complete text of the GNU Lesser General Public License
 version 2.1 can be found in /usr/share/common-licenses/LGPL-2.1.""",
    "Unicode-3.0": """\
 Permission is hereby granted, free of charge, to any person obtaining a copy
 of data files and any associated documentation (the "Data Files") or software
 and any associated documentation (the "Software") to deal in the Data Files or
 Software without restriction, including without limitation the rights to use,
 copy, modify, merge, publish, distribute, and/or sell copies of the Data Files
 or Software, and to permit persons to whom the Data Files or Software are
 furnished to do so, provided that either (a) this copyright and permission
 notice appear with all copies of the Data Files or Software, or (b) this
 copyright and permission notice appear in associated Documentation.
 .
 THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
 KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF THIRD
 PARTY RIGHTS. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN
 THIS NOTICE BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL
 DAMAGES, OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR
 PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS
 ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE
 DATA FILES OR SOFTWARE.
 .
 Except as contained in this notice, the name of a copyright holder shall not
 be used in advertising or otherwise to promote the sale, use or other dealings
 in these Data Files or Software without prior written authorization of the
 copyright holder.""",
}

# A copyright line: "Copyright" (with or without (c) or ©) and a year, or "Copyright (c)" and
# a name; never the word inside a licence's own text.
COPYRIGHT_LINE = re.compile(r"^\s*(?:Copyright\s*(?:\(c\)|©)?\s*\d{4}[^\n]*|Copyright\s*\(c\)\s*[A-Z][^\n]*)", re.M)


def dep5_licence(spdx: str) -> str:
    """An SPDX expression as DEP-5 writes it: `or`, `and`, the short names above."""
    text = spdx.replace("/", " OR ")
    parts = re.split(r"\s+(AND|OR)\s+", text)
    out = []
    for part in parts:
        if part in ("AND", "OR"):
            out.append(part.lower())
            continue
        bare = part.strip("()")
        if bare not in SPDX_TO_DEP5:
            sys.exit(f"make-copyright: no DEP-5 name for the licence {bare!r} ({spdx!r})")
        out.append(part.replace(bare, SPDX_TO_DEP5[bare]))
    return " ".join(out)


def holders(crate: Path, manifest: dict) -> list:
    """Copyright lines from the crate's licence files, else its authors."""
    lines = []
    for name in sorted(crate.iterdir()):
        if name.is_file() and re.match(r"(LICEN[CS]E|COPYING|COPYRIGHT)", name.name, re.I):
            try:
                text = name.read_text(errors="replace")
            except OSError:
                continue
            for found in COPYRIGHT_LINE.findall(text):
                line = re.sub(r"\s+", " ", found).strip()
                line = re.sub(r"^Copyright\s*(\(c\)|©)?\s*", "", line, flags=re.I)
                # The licence's own notice is not the crate's holder.
                if "Sam Hocevar" in line or "[yyyy]" in line or "<year>" in line or "<copyright holders>" in line:
                    continue
                if 8 < len(line) < 200 and line not in lines:
                    lines.append(line)
    if not lines:
        authors = manifest.get("package", {}).get("authors", [])
        lines = [re.sub(r"\s*<[^>]*>", "", a).strip() for a in authors if a.strip()]
    return lines or ["the crate's authors (no copyright line in the crate)"]


def main() -> int:
    third_party, vendor = Path(sys.argv[1]), Path(sys.argv[2])
    in_build = {}
    for line in third_party.read_text().splitlines():
        if line.startswith(("format:", "#")) or not line.strip():
            continue
        name, version, licence = line.split(" ", 2)
        in_build[name] = licence
    used_licences = {"Apache-2.0", "GPL-3+"}
    stanzas = []
    for crate in sorted(vendor.iterdir()):
        manifest = tomllib.loads((crate / "Cargo.toml").read_text())
        package = manifest["package"]
        spdx = package.get("license")
        if not spdx:
            sys.exit(f"make-copyright: {crate.name} names no licence; look at its source")
        licence = dep5_licence(spdx)
        for short in re.findall(r"[A-Za-z0-9.+-]+(?: with LLVM exception)?", licence):
            if short not in ("or", "and"):
                used_licences.add(short)
        where = "built into the binary" if package["name"] in in_build else "in the source package only (another platform, or build time)"
        stanzas.append(
            f"Files: vendor/{crate.name}/*\n"
            f"Copyright: " + "\n           ".join(holders(crate, manifest)) + "\n"
            f"License: {licence}\n"
            f"Comment: crate {package['name']} {package['version']}, {where}."
            + (f" {package['repository']}" if package.get("repository") else "")
            + "\n"
        )
    out = [
        "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/",
        "Upstream-Name: MagPlay",
        "Upstream-Contact: Painted Dog TV (Pty) Ltd",
        "Source: https://github.com/odofad/MagPlay",
        "Comment:",
        COMMENT,
        "",
        "Files: *",
        "Copyright: 2026 Painted Dog TV (Pty) Ltd",
        "License: Apache-2.0",
        "Comment: MagPlay's own source, usable under Apache-2.0 alone. The binary package,",
        " as linked, is GPL-3+ (the header's Comment).",
        "",
        "Files: debian/*",
        "Copyright: 2026 Painted Dog TV (Pty) Ltd",
        "License: Apache-2.0",
        "",
    ]
    out += stanzas
    for short in sorted(used_licences):
        if short in LICENCE_TEXTS:
            out.append(f"License: {short}\n{LICENCE_TEXTS[short]}\n")
        else:
            sys.exit(f"make-copyright: no text for the licence {short!r}; add it")
    sys.stdout.write("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
