# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Opens an exported DXF with ezdxf, audits it and compares it with the plan it came from.
Usage: python scripts/check_dxf.py plan.json plan-mm.dxf mm"""
import json, sys, ezdxf
plan, per = json.load(open(sys.argv[1], encoding="utf8")), 1e6 if sys.argv[3] == "mm" else 25.4e6
doc = ezdxf.readfile(sys.argv[2]); audit = doc.audit()
assert not audit.errors, audit.errors
msp = doc.modelspace()
sizes = lambda layer: sorted((round(max(v.dxf.location.x for v in e.vertices) - min(v.dxf.location.x for v in e.vertices), 4),
                              round(max(v.dxf.location.y for v in e.vertices) - min(v.dxf.location.y for v in e.vertices), 4))
                             for e in msp.query(f'POLYLINE[layer=="{layer}"]'))
want = sorted((round(p["rect"]["l"] / per, 4), round((p["rect"]["w"] if m["material"]["kind"] == "sheet" else 4e7) / per, 4))
              for m in plan["materials"] for s in m["sheets"] for p in s["placed"])
got = sizes("PARTS")
assert len(got) == len(want) and all(abs(a - b) < 2e-4 for g, w in zip(got, want) for a, b in zip(g, w))
cuts = sum(len(s["cuts"]) for m in plan["materials"] for s in m["sheets"])
assert len(msp.query('LINE[layer=="CUTS"]')) == cuts
print(f"{sys.argv[2]}: no audit errors, {len(got)} parts and {cuts} cuts match the plan")
