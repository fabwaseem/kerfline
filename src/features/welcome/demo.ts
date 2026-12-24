// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Cut, MaterialPlan, Part, Placed, Plan, Sheet, Unit } from "@/lib/ipc";
import { INCH, MM } from "@/lib/units";

type Strip = { w: number; parts: [string, number, number][] };

/** A small plan of strips, built by the same rules as a real one. */
export function demo(unit: Unit): { plan: Plan; m: MaterialPlan; sheet: Sheet } {
  const u = unit === "mm" ? MM : INCH;
  const kerf = unit === "mm" ? 3 * MM : INCH / 8;
  const [length, width] = unit === "mm" ? [2440 * u, 1220 * u] : [96 * u, 48 * u];
  const strips: Strip[] =
    unit === "mm"
      ? [
          {
            w: 560,
            parts: [
              ["Side", 720, 2],
              ["Bottom", 764, 1],
            ],
          },
          {
            w: 396,
            parts: [
              ["Door", 715, 2],
              ["Wall shelf", 900, 1],
            ],
          },
          {
            w: 180,
            parts: [
              ["Drawer front", 596, 3],
              ["Rail", 564, 1],
            ],
          },
        ]
      : [
          {
            w: 23,
            parts: [
              ["Side", 30, 2],
              ["Bottom", 33, 1],
            ],
          },
          {
            w: 15.5,
            parts: [
              ["Door", 29.5, 2],
              ["Wall shelf", 34, 1],
            ],
          },
          {
            w: 7,
            parts: [
              ["Drawer front", 23.5, 3],
              ["Rail", 22, 1],
            ],
          },
        ];
  const parts: Part[] = [];
  const placed: Placed[] = [];
  const cuts: Cut[] = [];
  const left: Sheet["left"] = [];
  let y = 0;
  for (const s of strips) {
    const h = s.w * u;
    const rest = { x: 0, y, l: length, w: width - y };
    cuts.push({ trim: false, axis: "along", at: y + h, piece: rest, fence: h, frees: [] });
    let x = 0;
    for (const [label, l, qty] of s.parts) {
      const id = String(parts.length);
      parts.push({
        id,
        label,
        group: "",
        qty,
        length: l * u,
        width: h,
        materialId: "demo",
        grain: "length",
        edges: { l1: null, l2: null, w1: null, w2: null },
        note: "",
      });
      for (let copy = 1; copy <= qty; copy++) {
        cuts.push({
          trim: false,
          axis: "across",
          at: x + l * u,
          piece: { x, y, l: length - x, w: h },
          fence: l * u,
          frees: [placed.length],
        });
        placed.push({ partId: id, copy, rect: { x, y, l: l * u, w: h }, turned: false });
        x += l * u + kerf;
      }
    }
    if (length > x) left.push({ rect: { x, y, l: length - x, w: h }, keep: false });
    y += h + kerf;
  }
  if (width > y) left.push({ rect: { x: 0, y, l: length, w: width - y }, keep: false });
  const sheet: Sheet = {
    stockId: "demo",
    offcut: "",
    length,
    width,
    cost: 0,
    placed,
    left,
    cuts,
    piece: null,
    closed: false,
    moved: [],
    ruined: [],
  };
  const m: MaterialPlan = {
    material: {
      id: "demo",
      name: "Oak veneer",
      kind: "sheet",
      finish: "oak",
      thickness: 18 * MM,
      grain: "length",
      kerf,
      trim: { left: 0, right: 0, top: 0, bottom: 0 },
      keepLength: 0,
      keepWidth: 0,
      sizes: [],
    },
    sheets: [sheet],
    unplaced: [],
    proven: false,
  };
  const plan: Plan = {
    options: { objective: "waste", firstCut: "either", useOffcuts: true, deductTape: false },
    parts,
    tapes: [],
    materials: [m],
    madeAt: "",
    rounds: 0,
  };
  return { plan, m, sheet };
}
