# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Saws every exported plan again, in Python, without sharing a line with the app.
Usage: python scripts/check_plans.py plans.jsonl
Method differs on purpose: pieces are followed by coordinates, and at the end the whole
sheet area must equal parts + leftovers + trimmed strips + saw dust exactly."""
import json, sys
from collections import Counter

def cut(piece, axis, at, kerf):
    a, b = ("x", "l") if axis == "across" else ("y", "w")
    lo, hi = piece[a], piece[a] + piece[b]
    s, e = max(lo, at), min(hi, at + kerf)
    assert at < hi and at + kerf >= lo, "blade misses"
    other = piece["w"] if axis == "across" else piece["l"]
    out = []
    for p, q in ((lo, at), (at + kerf, hi)):
        if q > p:
            n = dict(piece); n[a] = p; n[b] = q - p; out.append(n)
    return out, max(0, e - s) * other

def key(r): return (r["x"], r["y"], r["l"], r["w"])

def check(c):
    job, plan = c["job"], c["plan"]
    parts = {p["id"]: p for p in job["parts"]}
    tape = {t["id"]: t["thickness"] for t in c["tapes"]}
    mats = {m["id"]: m for m in c["materials"]}
    got, used = Counter(), Counter()
    cuts = 0
    for mp in plan["materials"]:
        for u in mp["unplaced"]: got[u["partId"]] += u["qty"]
        if not mp["sheets"]: continue
        m = mats[mp["material"]["id"]]; line = m["kind"] == "length"
        raw, went, came = [], Counter(), Counter()
        for n, s in enumerate(mp["sheets"]):
            if s.get("piece"):
                # Raw edges are found by place on the first sheet, not by handing them down.
                a = s["piece"]["sheet"]; assert a < n, "piece from a later sheet"
                z = next(x for x in mp["sheets"][a]["moved"] if x["id"] == s["stockId"])
                r, up = z["rect"], raw[a]
                assert 0 < z["length"] <= r["l"] and 0 < z["width"] <= r["w"], "piece grew"
                t = dict(left=up["left"] - r["x"], top=up["top"] - r["y"],
                         right=r["x"] + r["l"] - up["L"] + up["right"], bottom=r["y"] + r["w"] - up["W"] + up["bottom"])
                t = {k: max(0, v) for k, v in t.items()}
                if line: t["top"] = t["bottom"] = 0
                came[s["stockId"]] += 1
                L, W = z["length"], z["width"]
            else:
                used[s["stockId"]] += 1
                pool = c["offcuts"] if s["offcut"] else m["sizes"]
                z = next(z for z in pool if z["id"] == s["stockId"])
                L, W, t = z["length"], 1 if line else z["width"], m["trim"]
            raw.append(dict(t, L=L, W=W))
            assert (L, W) == (s["length"], s["width"])
            pieces = {(0, 0, L, W): dict(x=0, y=0, l=L, w=W)}
            dust = 0
            for k in s["cuts"]:
                p = pieces.pop(key(k["piece"]))
                new, d = cut(p, k["axis"], k["at"], m["kerf"]); dust += d; cuts += 1
                for n in new: pieces[key(n)] = n
            area = dust
            for p in s["placed"]:
                r = pieces.pop(key(p["rect"])); q = parts[p["partId"]]
                assert q["materialId"] == m["id"]
                l, w = q["length"], q["width"]
                if job["options"]["deductTape"] and not line:
                    e = q["edges"]
                    w -= sum(tape.get(e[i], 0) for i in ("l1", "l2")); l -= sum(tape.get(e[i], 0) for i in ("w1", "w2"))
                if line: w = 1
                assert sorted((l, w)) == sorted((r["l"], r["w"]))
                assert (r["l"], r["w"]) == ((w, l) if p["turned"] else (l, w))
                if not line and m["grain"] != "none" and q["grain"] != "any":
                    side = r["l"] if m["grain"] == "length" else r["w"]
                    assert side == (l if q["grain"] == "length" else w)
                got[p["partId"]] += 1; area += r["l"] * r["w"]
            for x in s["left"]:
                r = pieces.pop(key(x["rect"])); area += r["l"] * r["w"]
            for r0 in [x["rect"] for x in s.get("moved", [])] + s.get("ruined", []):
                r = pieces.pop(key(r0)); area += r["l"] * r["w"]
            for x in s.get("moved", []): went[x["id"]] += 1
            for r in pieces.values():
                edge = r["x"] + r["l"] <= t["left"] or r["x"] >= L - t["right"]
                if not line: edge = edge or r["y"] + r["w"] <= t["top"] or r["y"] >= W - t["bottom"]
                assert edge, "stray piece"
                area += r["l"] * r["w"]
            assert area == L * W, "area does not add up"
        assert went == came and all(v == 1 for v in went.values()), "pieces do not match"
        for z in m["sizes"]: assert z["buy"] or used[z["id"]] <= z["onHand"]
    for o in c["offcuts"]: assert used[o["id"]] <= 1
    for p in job["parts"]: assert got[p["id"]] == p["qty"], "wrong count"
    return cuts

n = cuts = 0
for line in open(sys.argv[1], encoding="utf8"):
    c = json.loads(line)
    try: cuts += check(c)
    except Exception as e: sys.exit(f"job {c['seed']}: {type(e).__name__} {e}")
    n += 1
print(f"{n} plans, {cuts} cuts, all possible and exact")
