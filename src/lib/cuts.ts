// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { missing } from "./format";
import type { Cut, MaterialPlan, Opened, Plan, Sheet } from "./ipc";

/** The saw's word for a cut, as printed on the cut list. */
export const word = (c: Cut, bar: boolean) =>
  c.trim ? "Trim" : bar ? "Cut" : c.axis === "along" ? "Rip" : "Crosscut";

/** What a cut finishes. */
export const frees = (plan: Plan, s: Sheet, c: Cut) =>
  c.frees
    .map((n) => {
      const q = s.placed[n];
      const p = q && plan.parts.find((x) => x.id === q.partId);
      if (!q || !p) return "";
      return `${p.label || "Part"}${p.qty > 1 ? `, ${q.copy} of ${p.qty}` : ""}`;
    })
    .filter(Boolean);

export const sheetKey = (m: MaterialPlan, n: number) => `${m.material.id}/${n + 1}`;
export const doneOn = (o: Opened, m: MaterialPlan, n: number) =>
  Math.min(o.progress[sheetKey(m, n)] ?? 0, m.sheets[n]?.cuts.length ?? 0);

/** Every sheet in the order it is cut. */
export function queue(p: Plan) {
  return p.materials.flatMap((m, material) => m.sheets.map((s, sheet) => ({ m, s, material, sheet })));
}
export const lost = (p: Plan) => p.materials.reduce((n, m) => n + missing(m), 0);
export const unitName = (m: MaterialPlan, n: number) =>
  m.material.kind === "sheet" ? (n === 1 ? "sheet" : "sheets") : n === 1 ? "length" : "lengths";
