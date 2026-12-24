# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Unpack the static WOFF (v1) files from @fontsource into TTF for the PDF engine.

krilla and rustybuzz read sfnt data, and @fontsource ships WOFF/WOFF2 only. WOFF v1 is
zlib-compressed sfnt tables, so this needs nothing beyond the standard library.
"""
import pathlib, struct, zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "core" / "assets" / "fonts"
FACES = [("chivo", s, w, "normal") for s in ("latin", "latin-ext", "vietnamese") for w in (400, 600, 700)] + [
    ("chivo-mono", s, w, "normal") for s in ("latin", "latin-ext", "vietnamese") for w in (400, 600)
]


def unpack(b: bytes) -> bytes:
    sig, flavor, _len, n = struct.unpack(">4sIIH", b[:14])
    assert sig == b"wOFF"
    recs = [struct.unpack(">4sIIII", b[44 + i * 20 : 64 + i * 20]) for i in range(n)]
    e = 0
    while 2 ** (e + 1) <= n:
        e += 1
    out = struct.pack(">IHHHH", flavor, n, 16 * 2**e, e, 16 * n - 16 * 2**e)
    off, body, table = 12 + 16 * n, b"", b""
    for tag, o, cl, ol, cs in recs:
        d = b[o : o + cl]
        d = zlib.decompress(d) if cl < ol else d
        assert len(d) == ol
        table += struct.pack(">4sIII", tag, cs, off + len(body), ol)
        body += d + b"\0" * (-ol % 4)
    return out + table + body


OUT.mkdir(parents=True, exist_ok=True)
for fam, sub, w, st in FACES:
    src = ROOT / "node_modules" / "@fontsource" / fam / "files" / f"{fam}-{sub}-{w}-{st}.woff"
    if not src.exists():
        print("missing", src.name)
        continue
    data = unpack(src.read_bytes())
    (OUT / f"{fam}-{sub}-{w}-{st}.ttf").write_bytes(data)
    print(src.stem, len(data))
