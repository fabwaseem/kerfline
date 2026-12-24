// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

/** Lengths are whole nanometres; see `src-tauri/core/src/units.rs`, the twin of this file. */
import type { Unit } from "./ipc";

export const MM = 1_000_000;
export const INCH = 25_400_000;
export const TICK = INCH / 64;
const MAX = 100_000 * MM;

export type Read = { ok: true; value: number } | { ok: false; error: string };
const no = (error: string): Read => ({ ok: false, error });
const FINE = "That is finer than Kerfline keeps exactly. Use up to three decimals, or 64ths of an inch.";

type Num = bigint | "fine" | null;

function digits(t: string): bigint | null {
  return /^\d{1,12}$/.test(t) ? BigInt(t) : null;
}

function number(raw: string, scale: number): Num {
  const s = raw.trim();
  const big = BigInt(scale);
  const slash = s.split("/");
  if (slash.length === 2) {
    const left = (slash[0] as string).trimEnd();
    const at = Math.max(left.lastIndexOf(" "), left.lastIndexOf("-"));
    const whole = at < 0 ? 0n : digits(left.slice(0, at).trim());
    const num = digits(at < 0 ? left : left.slice(at + 1).trim());
    const den = digits((slash[1] as string).trim());
    if (whole === null || num === null || !den) return null;
    const top = (whole * den + num) * big;
    return top % den === 0n ? top / den : "fine";
  }
  const parts = s.split(/[.,]/);
  if (slash.length > 2 || parts.length > 2) return null;
  const [a, b = ""] = parts as [string, string?];
  const whole = a === "" && b !== "" ? 0n : digits(a);
  if (whole === null) return null;
  const tail = b.replace(/0+$/, "");
  const frac = tail === "" ? 0n : digits(tail);
  if (frac === null || (b !== "" && !/^\d+$/.test(b))) return null;
  const ten = 10n ** BigInt(tail.length);
  const top = (whole * ten + frac) * big;
  return top % ten === 0n ? top / ten : "fine";
}

const SUFFIXES: [string, number][] = [
  ["inches", INCH],
  ["inch", INCH],
  ["mm", MM],
  ["cm", 10 * MM],
  ["in", INCH],
  ["ft", 12 * INCH],
  ['"', INCH],
  ["m", 1000 * MM],
];
const FRACTIONS: Record<string, string> = {
  "½": "1/2",
  "¼": "1/4",
  "¾": "3/4",
  "⅛": "1/8",
  "⅜": "3/8",
  "⅝": "5/8",
  "⅞": "7/8",
};

/** Reads `600`, `23,5`, `23 3/4`, `2' 3 1/2"`, `60 cm`. */
export function parse(text: string, unit: Unit): Read {
  const bad = no(`“${text.trim()}” is not a size.`);
  const s = text
    .trim()
    .toLowerCase()
    .replace(/[”“″]/g, '"')
    .replace(/[’‘′]/g, "'")
    .replace(/''/g, '"')
    .replace(/[\u00a0\u202f\t]/g, " ")
    .replace(/⁄/g, "/")
    .replace(/[½¼¾⅛⅜⅝⅞]/g, (c) => ` ${FRACTIONS[c]}`)
    .trim();
  if (!s) return no("Enter a size.");
  if (s.startsWith("-")) return no("A size cannot be negative.");
  const done = (n: Num): Read => {
    if (n === null) return bad;
    if (n === "fine") return no(FINE);
    return n > BigInt(MAX)
      ? no("That is longer than 100 m. Check the size and its unit.")
      : { ok: true, value: Number(n) };
  };
  const foot = s.indexOf("'");
  if (foot >= 0) {
    const feet = number(s.slice(0, foot), 12 * INCH);
    let rest = s.slice(foot + 1).trim();
    if (!rest || typeof feet !== "bigint") return done(feet);
    rest = rest
      .replace(/"+$/, "")
      .replace(/(in)+$/, "")
      .trim()
      .replace(/^-+/, "");
    const inches = number(rest, INCH);
    return done(typeof inches === "bigint" ? feet + inches : inches);
  }
  for (const [suffix, scale] of SUFFIXES)
    if (s.endsWith(suffix)) return done(number(s.slice(0, -suffix.length), scale));
  return done(number(s, unit === "mm" ? MM : INCH));
}

/** The bare number. `≈` marks a value that had to be rounded. */
export function show(value: number, unit: Unit): string {
  const sign = value < 0 ? "-" : "";
  const n = Math.abs(value);
  if (unit === "mm") {
    const micro = Math.floor((n + 500) / 1000);
    const f = String(micro % 1000)
      .padStart(3, "0")
      .replace(/0+$/, "");
    return `${n % 1000 ? "≈" : ""}${sign}${Math.floor(micro / 1000)}${f ? `.${f}` : ""}`;
  }
  const ticks = Math.floor((n + TICK / 2) / TICK);
  const whole = Math.floor(ticks / 64);
  let num = ticks % 64;
  let den = 64;
  while (num && num % 2 === 0) {
    num /= 2;
    den /= 2;
  }
  const frac = num ? `${num}/${den}` : "";
  const text = whole && frac ? `${whole} ${frac}` : frac || String(whole);
  return `${n % TICK ? "≈" : ""}${sign}${text}`;
}

export const pair = (l: number, w: number, unit: Unit) =>
  w > 1 ? `${show(l, unit)} × ${show(w, unit)}` : show(l, unit);
