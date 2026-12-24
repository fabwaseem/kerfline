// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "vitest";
import { demo } from "./demo";

test.each(["mm", "in"] as const)("the first drawing anyone sees can be cut (%s)", (unit) => {
  const { sheet, m } = demo(unit);
  const k = m.material.kerf;
  for (const [i, a] of sheet.placed.entries()) {
    expect(a.rect.x + a.rect.l).toBeLessThanOrEqual(sheet.length);
    expect(a.rect.y + a.rect.w).toBeLessThanOrEqual(sheet.width);
    for (const b of sheet.placed.slice(i + 1)) {
      const apart =
        a.rect.x + a.rect.l + k <= b.rect.x ||
        b.rect.x + b.rect.l + k <= a.rect.x ||
        a.rect.y + a.rect.w + k <= b.rect.y ||
        b.rect.y + b.rect.w + k <= a.rect.y;
      expect(apart).toBe(true);
    }
  }
});
