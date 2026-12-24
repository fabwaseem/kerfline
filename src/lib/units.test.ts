// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "vitest";
import type { Unit } from "./ipc";
import { parse, show, TICK } from "./units";
import cases from "./units.cases.json";

test("reads and shows exactly what the Rust twin does", () => {
  for (const [text, unit, want] of cases.parse as [string, Unit, number | null][]) {
    const r = parse(text, unit);
    expect(r.ok ? r.value : null, `${text} ${unit}`).toBe(want);
  }
  for (const [n, unit, want] of cases.show as [number, Unit, string][]) expect(show(n, unit)).toBe(want);
});

test("what is shown reads back as the same length", () => {
  for (let i = 1; i < 6000; i++) {
    expect(parse(show(i * TICK, "in"), "in")).toEqual({ ok: true, value: i * TICK });
    expect(parse(show(i * 1000, "mm"), "mm")).toEqual({ ok: true, value: i * 1000 });
  }
});

test("a refused size says why", () => {
  const why = (t: string) => {
    const r = parse(t, "mm");
    return r.ok ? "" : r.error;
  };
  expect(why("abc")).toContain("not a size");
  expect(why("-3")).toContain("negative");
  expect(why("1/128 in")).toContain("finer");
  expect(why("200 m")).toContain("100 m");
});
