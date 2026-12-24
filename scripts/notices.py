# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Collects the licences of everything that ships on any system into THIRD-PARTY-NOTICES.txt.
Stops at a licence that is not known to go together with AGPL-3.0-only."""
import json, re, shutil, subprocess
from pathlib import Path
root = Path(__file__).resolve().parent.parent
run = lambda *a, cwd: subprocess.run([shutil.which(a[0]) or a[0], *a[1:]], cwd=cwd, capture_output=True, text=True, encoding="utf8", check=True).stdout
rust = root / "src-tauri"
TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"]
# Permissive ones, the Mozilla licence, which allows the GPL family, and the font licence.
FITS = {"MIT", "MIT-0", "Apache-2.0", "BSD-1-Clause", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "BSL-1.0", "CC0-1.0",
        "Unlicense", "Unicode-3.0", "MPL-2.0", "OFL-1.1", "AGPL-3.0-only", "GPL-3.0-or-later", "LGPL-3.0-or-later"}
def fits(l):
    """An SPDX expression: one side of every OR, and all of every AND."""
    t = re.findall(r"\(|\)|OR|AND|WITH [\w.\-]+|[\w.\-]+", l.replace("/", " OR "))
    def either():
        ok = both()
        while t and t[0] == "OR":
            t.pop(0); ok = both() or ok
        return ok
    def both():
        ok = one()
        while t and t[0] == "AND":
            t.pop(0); ok = one() and ok
        return ok
    def one():
        x = t.pop(0)
        if x == "(":
            ok = either(); t.pop(0); return ok
        # An exception only adds permissions.
        if t and t[0].startswith("WITH"): t.pop(0)
        return x in FITS
    return bool(t) and either()
packages = {}
for target in TARGETS:
    tree = run("cargo", "tree", "--locked", "-p", "kerfline", "-e", "normal", "--target", target, "--prefix", "none", "-f", "{p}", cwd=rust)
    used = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
    for p in json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target, cwd=rust))["packages"]:
        if (p["name"], "v" + p["version"]) in used and p["source"]:
            packages[p["name"], p["version"]] = (p["license"] or "", Path(p["manifest_path"]).parent, p["repository"] or "", ", ".join(p["authors"]))
every = [(*k, *v) for k, v in packages.items()]
for kind, all in json.loads(run("npx", "pnpm", "licenses", "list", "--prod", "--json", cwd=root)).items():
    for p in all:
        for v, d in zip(p["versions"], p["paths"]):
            every.append((p["name"], v, kind, Path(d), p.get("homepage") or "", p.get("author") or ""))
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
BSD = """Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE."""
def text(d):
    f = [x for x in sorted(d.iterdir()) if x.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense|ofl)", x.name)]
    return "\n\n".join(x.read_text(encoding="utf8", errors="replace").strip() for x in f)
bad, bare, out, seen = [], [], [], {}
for n, v, l, d, url, who in sorted(every, key=lambda e: e[0].lower()):
    if not fits(l):
        bad.append((n, v, l))
    # An authors' line may hold an address; the name is enough.
    who = re.sub(r"\s*<[^>]*>", "", who)
    t = text(d)
    if not t:
        bare.append((n, l))
        t = f"Copyright its authors{': ' + who if who else ''}. Licensed under {l}.\n\n"
        t += MIT if "MIT" in l else BSD if "BSD-3" in l else "The full text is at https://mozilla.org/MPL/2.0/ and the source at the address above."
        assert "MIT" in l or "BSD-3" in l or "MPL-2.0" in l, l
    out.append((n, v, l, url, t))
assert not bad, f"May not ship: {bad}"
groups = {}
for n, v, l, url, t in out:
    groups.setdefault(re.sub(r"\s+", " ", t), (t, []))[1].append(f"{n} {v} ({l}) {url}".strip())
s = ["Kerfline contains the open-source software below. Thank you to everyone who wrote it.", ""]
for t, names in groups.values():
    s += ["=" * 78, *names, "-" * 78, t, ""]
standard = {i for _, _, l, _, _ in out for i in re.findall(r"[A-Za-z][\w.\-]+", l)} - {"OR", "AND", "WITH"}
(root / "THIRD-PARTY-NOTICES.txt").write_text("\n".join(s), encoding="utf8")
print(len(out), "packages;", len(bare), "without a licence file:", bare)
print("licences:", sorted(standard))
