// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { MaterialPlan, Part, Placed, Plan, Sheet } from "./ipc";

const whole = new Set(["JPY", "KRW", "CLP", "ISK", "VND"]);
export const digits = (currency: string) => (whole.has(currency) ? 0 : 2);

export function money(cents: number, currency: string): string {
  const d = digits(currency);
  try {
    return new Intl.NumberFormat("en-GB", {
      style: "currency",
      currency,
      currencyDisplay: "narrowSymbol",
      minimumFractionDigits: d,
      maximumFractionDigits: d,
    }).format(cents / 10 ** d);
  } catch {
    return `${currency} ${(cents / 10 ** d).toFixed(d)}`;
  }
}

/** `12.50`, `12,5` or `1200` to whole cents, or null. */
export function readMoney(text: string, currency: string): number | null {
  const t = text.trim().replace(/[^\d.,-]/g, "");
  const m = /^(\d{1,9})(?:[.,](\d{0,2}))?$/.exec(t);
  if (!m) return t === "" && text.trim() === "" ? 0 : null;
  const d = digits(currency);
  const cents = (m[2] ?? "").padEnd(2, "0");
  return d === 0 ? Number(m[1]) : Number(m[1]) * 100 + Number(cents);
}
export const plainMoney = (cents: number, currency: string) =>
  (cents / 10 ** digits(currency)).toFixed(digits(currency));

export const count = (n: number, one: string, many = `${one}s`) =>
  `${n.toLocaleString("en-GB")} ${n === 1 ? one : many}`;

export function ago(iso: string): string {
  const d = new Date(iso);
  const days = Math.floor((startOfDay(new Date()) - startOfDay(d)) / 86_400_000);
  if (days <= 0) return `Today, ${d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`;
  if (days === 1) return "Yesterday";
  return d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
}
const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

const area = (r: { l: number; w: number }) => (r.l / 1e6) * (r.w / 1e6);
export const sheetArea = (s: Sheet) => area({ l: s.length, w: s.width });
export const usedArea = (s: Sheet) => s.placed.reduce((n, p) => n + area(p.rect), 0);
export const keptArea = (s: Sheet) => s.left.reduce((n, l) => n + (l.keep ? area(l.rect) : 0), 0);

/** Shares of the stock that become parts, go back to the rack, and are lost. */
export function shares(sheets: Sheet[]) {
  // A piece from the bench was counted with its sheet. On its own it is a whole.
  const whole = sheets.some((s) => !s.piece) ? sheets.filter((s) => !s.piece) : sheets;
  const all = whole.reduce((n, s) => n + sheetArea(s), 0) || 1;
  const used = sheets.reduce((n, s) => n + usedArea(s), 0) / all;
  const kept = sheets.reduce((n, s) => n + keptArea(s), 0) / all;
  return { used, kept, lost: Math.max(0, 1 - used - kept) };
}
export const percent = (x: number) => `${(x * 100).toFixed(1)}%`;

export const allSheets = (p: Plan) => p.materials.flatMap((m) => m.sheets);
/** Sheets that come off the shelf or the rack. */
export const stockOf = (sheets: Sheet[]) => sheets.filter((s) => !s.piece);
export const origin = (s: Sheet) => (s.piece ? `piece ${s.piece.tag}` : s.offcut ? `offcut ${s.offcut}` : "");
export const partOf = (p: Plan, q: Placed): Part | undefined => p.parts.find((x) => x.id === q.partId);
export const missing = (m: MaterialPlan) => m.unplaced.reduce((n, u) => n + u.qty, 0);
