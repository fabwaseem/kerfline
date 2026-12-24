// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

/** Wood drawn from arithmetic: no photographs, and no two sheets alike. */
import type { Finish } from "./ipc";

type Wood = {
  light: [number, number, number];
  dark: [number, number, number];
  /** Width of one veneer leaf as a share of the sheet's width. */
  leaf: number;
  /** Growth rings from the middle of a leaf to its edge. */
  rings: number;
  /** How far the arches reach. */
  arch: number;
  /** How strongly rings show, and pores. */
  ring: number;
  pore: number;
  wave: number;
};

const WOODS: Record<Exclude<Finish, "mdf" | "white" | "metal">, Wood> = {
  birch: {
    light: [236, 212, 172],
    dark: [203, 166, 118],
    leaf: 1.25,
    rings: 15,
    arch: 7,
    ring: 0.42,
    pore: 0.14,
    wave: 0.2,
  },
  oak: {
    light: [217, 184, 134],
    dark: [160, 118, 70],
    leaf: 0.26,
    rings: 9,
    arch: 4,
    ring: 0.62,
    pore: 0.42,
    wave: 0.16,
  },
  walnut: {
    light: [142, 101, 72],
    dark: [74, 47, 33],
    leaf: 0.26,
    rings: 7,
    arch: 5,
    ring: 0.75,
    pore: 0.3,
    wave: 0.24,
  },
  pine: {
    light: [239, 209, 152],
    dark: [205, 148, 82],
    leaf: 0.9,
    rings: 6,
    arch: 3,
    ring: 0.8,
    pore: 0.06,
    wave: 0.18,
  },
};

/** Text on this wood is light. */
export const isDark = (f: Finish) => f === "walnut";

function hash(x: number, y: number, s: number) {
  let h = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(s, 1274126177);
  h = Math.imul(h ^ (h >>> 13), 1103515245);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
function noise(x: number, y: number, s: number) {
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const u = x - xi;
  const v = y - yi;
  const a = u * u * (3 - 2 * u);
  const b = v * v * (3 - 2 * v);
  const top = hash(xi, yi, s) * (1 - a) + hash(xi + 1, yi, s) * a;
  const low = hash(xi, yi + 1, s) * (1 - a) + hash(xi + 1, yi + 1, s) * a;
  return top * (1 - b) + low * b;
}

function paint(finish: Finish, seed: number, w: number, h: number): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d");
  if (!g) return c;
  const img = g.createImageData(w, h);
  const d = img.data;
  const wood = finish === "mdf" || finish === "white" || finish === "metal" ? null : WOODS[finish];
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let r: number;
      let gr: number;
      let b: number;
      if (!wood) {
        const n = hash(x, y, seed);
        if (finish === "mdf") {
          const cloud = noise(x / 40, y / 40, seed) * 5;
          const v = (n - 0.5) * 15 + cloud;
          [r, gr, b] = [189 + v, 160 + v, 121 + v];
        } else if (finish === "white") {
          const v = (n - 0.5) * 3;
          [r, gr, b] = [240 + v, 241 + v, 238 + v];
        } else {
          const v = (noise(x / 90, y * 0.9, seed) - 0.5) * 26;
          [r, gr, b] = [176 + v, 181 + v, 184 + v];
        }
      } else {
        const u = x / h;
        const across = y / h / wood.leaf + (wood.leaf > 1 ? 0.12 + (seed % 7) * 0.02 : 0);
        const leaf = Math.floor(across);
        // Leaves are laid like the pages of a book, each mirroring the last.
        const v = across - leaf;
        const from = (leaf % 2 ? 1 - v : v) - 0.5;
        const drift = (noise(u * 0.9, leaf, seed) - 0.5) * 0.26;
        const bend = (noise(u * 2.2, from * 3 + 9, seed + 3) - 0.5) * wood.wave;
        const off = Math.abs(from + drift * 0.6 + bend * 0.35);
        const arch = Math.exp(-((off / 0.17) ** 2)) * wood.arch;
        const t = off * wood.rings * 2 + arch * (0.2 * u + noise(u * 0.7, 3, seed + 5)) + bend * 2;
        const f = t - Math.floor(t);
        // Early wood fades in, late wood stops sharply.
        const line = f < 0.86 ? (f / 0.86) ** 3 : 1 - (f - 0.86) / 0.14;
        const tone = noise(u * 1.3, across * 2.4, seed + 11) * 0.36;
        const pore = noise(x / 26, y * 1.25, seed + 17);
        const streak = pore > 0.7 ? ((pore - 0.7) / 0.3) * wood.pore : 0;
        const seam = wood.leaf < 0.5 && (v < 0.004 || v > 0.996) ? 0.16 : 0;
        const m = Math.min(1, line * wood.ring * 0.62 + tone + streak + seam);
        const grit = (hash(x, y, seed) - 0.5) * 5;
        r = wood.light[0] + (wood.dark[0] - wood.light[0]) * m + grit;
        gr = wood.light[1] + (wood.dark[1] - wood.light[1]) * m + grit;
        b = wood.light[2] + (wood.dark[2] - wood.light[2]) * m + grit;
      }
      const i = (y * w + x) * 4;
      d[i] = r;
      d[i + 1] = gr;
      d[i + 2] = b;
      d[i + 3] = 255;
    }
  }
  g.putImageData(img, 0, 0);
  return c;
}

const kept = new Map<string, HTMLCanvasElement>();
/** Eight sheets of each kind are enough that neighbours never match. */
export function wood(finish: Finish, seed: number, small: boolean, long: number): HTMLCanvasElement {
  // Bars are far longer than wide, and need a texture of about that shape.
  const shape = long > 6 ? "bar" : small ? "small" : "full";
  const key = `${finish}/${seed % 8}/${shape}`;
  const old = kept.get(key);
  if (old) return old;
  const [w, h] = shape === "bar" ? [1400, 64] : small ? [260, 130] : [1500, 750];
  const c = paint(finish, (seed % 8) * 31 + 7, w as number, h as number);
  if (kept.size > 40) kept.delete(kept.keys().next().value as string);
  kept.set(key, c);
  return c;
}
