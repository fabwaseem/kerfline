// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

/** Draws one sheet or bar with its parts and cuts. Used for the plan, the thumbnails and the workshop. */
import { isDark, wood } from "@/lib/grain";
import type { Cut, MaterialPlan, Part, Plan, Rect, Sheet, Unit } from "@/lib/ipc";
import { pair, show } from "@/lib/units";

export type Look = {
  /** Behind the sheet: seen through saw cuts. */
  ground: string;
  chalk: string;
};
export const LIGHT: Look = { ground: "#eef0ed", chalk: "#1d5a9f" };
export const DARK: Look = { ground: "#1c1b19", chalk: "#1d5a9f" };

export type Frame = { scale: number; ox: number; oy: number };
export type Draw = {
  plan: Plan;
  m: MaterialPlan;
  sheet: Sheet;
  seed: number;
  unit: Unit;
  look: Look;
  /** Cuts made so far, with the running one as a fraction. Null shows the whole plan. */
  step: number | null;
  /** Part under the pointer. */
  over?: number | null;
  /** Only the wood, the parts and the cuts: no words. */
  small?: boolean;
  /** Workshop: only the running cut is chalked. */
  focus?: boolean;
  /** Chalk every cut that is still to come. */
  chalk?: boolean;
};

/** How a sheet is laid in the space there is. */
export function fit(sheet: Sheet, w: number, h: number, pad: number, bar: boolean): Frame {
  const sw = bar ? 1 : sheet.width;
  const scale = bar
    ? Math.max(1e-12, (w - pad * 2) / sheet.length)
    : Math.max(1e-12, Math.min((w - pad * 2) / sheet.length, (h - pad * 2) / sw));
  return { scale, ox: (w - sheet.length * scale) / 2, oy: bar ? pad : (h - sw * scale) / 2 };
}

type Box = { x: number; y: number; w: number; h: number };

export function draw(g: CanvasRenderingContext2D, d: Draw, f: Frame, barHeight = 0) {
  const { m, sheet, plan } = d;
  const bar = m.material.kind === "length";
  const high = bar ? barHeight : sheet.width * f.scale;
  const long = sheet.length * f.scale;
  const box = (r: Rect): Box => ({
    x: f.ox + r.x * f.scale,
    y: bar ? f.oy : f.oy + r.y * f.scale,
    w: r.l * f.scale,
    h: bar ? high : r.w * f.scale,
  });
  const kerf = m.material.kerf;
  const cutRect = (c: Cut): Rect =>
    c.axis === "across"
      ? { x: c.at, y: c.piece.y, l: Math.min(kerf, sheet.length - c.at), w: c.piece.w }
      : { x: c.piece.x, y: c.at, l: c.piece.l, w: Math.min(kerf, sheet.width - c.at) };
  const step = d.step;
  const done = step === null ? 0 : Math.floor(step);
  const dark = isDark(m.material.finish);
  const ink = dark ? "#f7ecdd" : "#262019";
  const clear = m.material.finish === "white" || m.material.finish === "metal";

  g.save();
  // The board, a little proud of the bench.
  if (!d.small) {
    g.fillStyle = "rgba(38,28,14,0.2)";
    g.fillRect(f.ox + 2, f.oy + 3, long, high);
  }
  g.beginPath();
  g.rect(f.ox, f.oy, long, high);
  g.clip();
  const w = wood(m.material.finish, d.seed, d.small ?? false, bar ? 20 : sheet.length / sheet.width);
  g.imageSmoothingQuality = "high";
  if (m.material.grain === "width" && !bar) {
    g.save();
    g.translate(f.ox, f.oy + high);
    g.rotate(-Math.PI / 2);
    g.drawImage(w, 0, 0, high, long);
    g.restore();
  } else g.drawImage(w, f.ox, f.oy, long, high);

  // Everything that is not a part is pushed back.
  const freed = new Set<number>();
  if (step !== null) for (const c of sheet.cuts.slice(0, done)) for (const n of c.frees) freed.add(n);
  g.save();
  g.beginPath();
  g.rect(f.ox, f.oy, long, high);
  for (const p of sheet.placed) {
    const b = box(p.rect);
    g.rect(b.x, b.y, b.w, b.h);
  }
  g.clip("evenodd");
  g.fillStyle = dark ? "rgba(20,14,10,0.5)" : "rgba(52,42,26,0.34)";
  g.fillRect(f.ox, f.oy, long, high);
  g.restore();
  for (const l of sheet.left) {
    if (!l.keep) continue;
    const b = box(l.rect);
    g.fillStyle = dark ? "rgba(120,90,66,0.55)" : "rgba(255,250,236,0.34)";
    g.fillRect(b.x, b.y, b.w, b.h);
  }

  // Parts.
  const numbered = !bar && !(d.focus ?? false) && step === null;
  sheet.placed.forEach((p, i) => {
    const b = box(p.rect);
    const lit = step === null || freed.has(i);
    if (d.over === i) {
      g.fillStyle = "rgba(29,90,159,0.26)";
      g.fillRect(b.x, b.y, b.w, b.h);
    } else if (step !== null && !lit) {
      g.fillStyle = dark ? "rgba(20,14,10,0.2)" : "rgba(60,48,30,0.12)";
      g.fillRect(b.x, b.y, b.w, b.h);
    } else if (lit && !d.small) {
      g.fillStyle = dark ? "rgba(255,240,220,0.05)" : "rgba(255,252,244,0.2)";
      g.fillRect(b.x, b.y, b.w, b.h);
    }
    if (d.small) {
      g.strokeStyle = dark ? "rgba(255,240,220,0.6)" : "rgba(38,32,25,0.55)";
      g.lineWidth = 1;
      g.strokeRect(b.x + 0.5, b.y + 0.5, Math.max(0, b.w - 1), Math.max(0, b.h - 1));
      return;
    }
    const part = plan.parts.find((x) => x.id === p.partId);
    if (part && !bar) tapes(g, part, p.turned, b, ink);
    // The name keeps clear of the tape lines, and in a narrow part of the cut numbers too.
    const [top, bottom, left, right] = part && !bar && b.w >= 24 && b.h >= 24 ? taped(part, p.turned) : [];
    const side = numbered && b.h < 50 && b.w > 90 ? 13 : 0;
    const x0 = Math.max(left ? 7 : 0, side);
    const y0 = top ? 6 : 0;
    const free = {
      x: b.x + x0,
      y: b.y + y0,
      w: b.w - x0 - Math.max(right ? 7 : 0, side),
      h: b.h - y0 - (bottom ? 6 : 0),
    };
    if (part) label(g, part, p.copy, p.rect, free, ink, d.unit, bar);
  });
  if (!d.small)
    for (const l of sheet.left) {
      if (!l.keep) continue;
      const b = box(l.rect);
      const text = bar ? show(l.rect.l, d.unit) : pair(l.rect.l, l.rect.w, d.unit);
      words(g, ["Keep", text], b, dark ? "rgba(247,236,221,0.92)" : "rgba(38,32,25,0.9)", 12);
    }

  // Wood that went on to be cut again, and wood that is lost.
  for (const x of [
    ...sheet.moved.map((q) => ({ rect: q.rect, text: `Piece ${q.id.replace("bench-", "")}`, lost: false })),
    ...sheet.ruined.map((rect) => ({ rect, text: "Spoiled", lost: true })),
  ]) {
    const b = box(x.rect);
    g.save();
    g.beginPath();
    g.rect(b.x, b.y, b.w, b.h);
    g.clip();
    g.fillStyle = x.lost ? "rgba(168,51,31,0.32)" : d.look.ground;
    g.globalAlpha = x.lost ? 1 : 0.8;
    g.fillRect(b.x, b.y, b.w, b.h);
    g.globalAlpha = 1;
    if (x.lost) {
      g.strokeStyle = "#a8331f";
      g.lineWidth = d.small ? 1 : 2;
      g.beginPath();
      g.moveTo(b.x, b.y);
      g.lineTo(b.x + b.w, b.y + b.h);
      g.moveTo(b.x + b.w, b.y);
      g.lineTo(b.x, b.y + b.h);
      g.stroke();
    }
    g.restore();
    if (!d.small) {
      const ground = d.look.ground === DARK.ground ? "#ece7dc" : "#262019";
      words(g, [x.text, ""], b, x.lost ? ink : ground, 13);
    }
  }

  if (!d.small || step !== null)
    // Cuts already made show the bench through them.
    sheet.cuts.forEach((c, i) => {
      const b = box(cutRect(c));
      const thin = d.small ? 1 : 1.5;
      const across = c.axis === "across";
      const wide = Math.max(thin, across ? b.w : b.h);
      if (step !== null && i < step) {
        const part = Math.min(1, step - i);
        g.fillStyle = d.look.ground;
        if (across) g.fillRect(b.x, b.y, wide, b.h * part);
        else g.fillRect(b.x, b.y, b.w * part, wide);
        if (part < 1 && !d.small)
          saw(
            g,
            across ? b.x + wide / 2 : b.x + b.w * part,
            across ? b.y + b.h * part : b.y + wide / 2,
            d.look,
          );
      }
      const now = step !== null && i === done;
      const coming = step === null || i >= step || now;
      if (!coming || (step !== null && !now && !d.chalk)) return;
      // A chalk line: solid, with powder at its sides.
      const x = across ? b.x + wide / 2 : b.x;
      const y = across ? b.y : b.y + wide / 2;
      const from = now && step !== null ? step - done : 0;
      g.save();
      g.beginPath();
      if (across) {
        g.moveTo(x, y + b.h * from);
        g.lineTo(x, y + b.h);
      } else {
        g.moveTo(x + b.w * from, y);
        g.lineTo(x + b.w, y);
      }
      const strong = now || step === null;
      if (!d.small) {
        g.strokeStyle = clear
          ? "rgba(29,90,159,0.2)"
          : dark
            ? "rgba(140,190,240,0.4)"
            : "rgba(250,250,245,0.62)";
        g.lineWidth = Math.max(wide, 2) + (now ? 5 : 3);
        g.stroke();
      }
      g.strokeStyle = dark ? "#a9cef3" : d.look.chalk;
      g.globalAlpha = strong ? 1 : 0.5;
      g.lineWidth = now ? Math.max(wide, 3) : Math.max(1, Math.min(wide, 3));
      g.stroke();
      g.restore();
    });
  // At the saw only the piece on the table counts.
  const onSaw = d.focus && step !== null ? sheet.cuts[done] : undefined;
  if (onSaw) {
    const b = box(onSaw.piece);
    g.save();
    g.beginPath();
    g.rect(f.ox, f.oy, long, high);
    g.rect(b.x, b.y, b.w, b.h);
    g.clip("evenodd");
    g.globalAlpha = 0.66;
    g.fillStyle = d.look.ground;
    g.fillRect(f.ox, f.oy, long, high);
    g.restore();
  }
  // Numbers last, over everything.
  const discs: [number, number][] = [];
  if (!d.small && !(d.focus ?? false))
    sheet.cuts.forEach((c, i) => {
      if (step !== null && (i < done || (!d.chalk && i !== done))) return;
      const b = box(cutRect(c));
      const across = c.axis === "across";
      if ((across ? b.h : b.w) < 26) return;
      const [x, y] = clearSpot(b, across, discs, f, long, high);
      discs.push([x, y]);
      disc(g, String(i + 1), x, y, d.look);
    });
  g.restore();
  g.strokeStyle = dark ? "rgba(30,20,12,0.9)" : "rgba(70,52,28,0.75)";
  g.lineWidth = 1;
  g.strokeRect(f.ox - 0.5, f.oy - 0.5, long + 1, high + 1);
}

/** Slides a number along its line until it stands clear of the ones before it. */
function clearSpot(
  b: Box,
  across: boolean,
  taken: [number, number][],
  f: Frame,
  long: number,
  high: number,
): [number, number] {
  const spot = (slide: number): [number, number] => [
    Math.min(Math.max(across ? b.x + b.w / 2 : b.x + slide, f.ox + 9), f.ox + long - 9),
    Math.min(Math.max(across ? b.y + slide : b.y + b.h / 2, f.oy + 9), f.oy + high - 9),
  ];
  for (let slide = 10; slide < (across ? b.h : b.w); slide += 20) {
    const [x, y] = spot(slide);
    if (!taken.some(([p, q]) => Math.abs(p - x) < 20 && Math.abs(q - y) < 17)) return [x, y];
  }
  return spot(10);
}

function saw(g: CanvasRenderingContext2D, x: number, y: number, look: Look) {
  g.save();
  g.fillStyle = "#fff";
  g.strokeStyle = look.chalk;
  g.lineWidth = 3;
  g.beginPath();
  g.arc(x, y, 6, 0, Math.PI * 2);
  g.fill();
  g.stroke();
  g.restore();
}

function disc(g: CanvasRenderingContext2D, text: string, x: number, y: number, look: Look) {
  g.save();
  g.font = '600 11px "Chivo Mono", monospace';
  const w = Math.max(16, g.measureText(text).width + 7);
  g.fillStyle = look.chalk;
  g.fillRect(x - w / 2, y - 8, w, 16);
  g.fillStyle = "#fff";
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(text, x, y + 0.5);
  g.restore();
}

/** Top, bottom, left and right, as the part lies on the sheet. */
function taped(p: Part, turned: boolean) {
  const { l1, l2, w1, w2 } = p.edges;
  return turned ? [w1, w2, l1, l2] : [l1, l2, w1, w2];
}

/** A bold line just inside each taped edge. */
function tapes(g: CanvasRenderingContext2D, p: Part, turned: boolean, b: Box, ink: string) {
  const [top, bottom, left, right] = taped(p, turned);
  if (b.w < 24 || b.h < 24) return;
  g.fillStyle = ink;
  const t = 2;
  const o = 4;
  if (top) g.fillRect(b.x + o, b.y + o, b.w - 2 * o, t);
  if (bottom) g.fillRect(b.x + o, b.y + b.h - o - t, b.w - 2 * o, t);
  if (left) g.fillRect(b.x + o, b.y + o, t, b.h - 2 * o);
  if (right) g.fillRect(b.x + b.w - o - t, b.y + o, t, b.h - 2 * o);
}

function label(
  g: CanvasRenderingContext2D,
  p: Part,
  copy: number,
  r: Rect,
  b: Box,
  ink: string,
  unit: Unit,
  bar: boolean,
) {
  const name = p.label || "Part";
  const size = bar ? show(r.l, unit) : pair(r.l, r.w, unit);
  // Larger where there is room, for a large screen or one across the bench.
  const big = Math.max(13, Math.min(20, b.w / 16, b.h / 9));
  words(g, [p.qty > 1 ? `${name}, ${copy} of ${p.qty}` : name, size], b, ink, big);
}

/** Up to two lines in the middle of a box, turned if it is tall, smaller or fewer if it is tight. */
function words(g: CanvasRenderingContext2D, lines: [string, string], b: Box, ink: string, size: number) {
  const tall = b.h > b.w * 1.4 && b.w < 130;
  const [w, h] = tall ? [b.h, b.w] : [b.w, b.h];
  if (h < 13 || w < 28) return;
  g.save();
  g.beginPath();
  g.rect(b.x, b.y, b.w, b.h);
  g.clip();
  g.translate(b.x + b.w / 2, b.y + b.h / 2);
  if (tall) g.rotate(-Math.PI / 2);
  g.fillStyle = ink;
  g.textAlign = "center";
  g.textBaseline = "middle";
  const room = w - 14;
  const both = h >= 27 && lines[1] !== "";
  const s = Math.max(10.5, Math.min(size, both ? h / 2.5 : h - 4));
  const mono = `500 ${s}px "Chivo Mono", monospace`;
  const sans = `600 ${s}px Chivo, sans-serif`;
  const put = (text: string, font: string, y: number) => {
    g.font = font;
    g.wordSpacing = font === mono ? "-0.28em" : "0px";
    const wide = g.measureText(text).width;
    if (wide > room * 1.25) {
      let cut = text;
      while (cut.length > 3 && g.measureText(`${cut}…`).width > room) cut = cut.slice(0, -1);
      if (cut.length > 3) g.fillText(`${cut}…`, 0, y);
      return;
    }
    g.fillText(text, 0, y, room);
  };
  if (both) {
    put(lines[0], sans, -s * 0.62);
    put(lines[1], mono, s * 0.68);
  } else {
    g.font = mono;
    g.wordSpacing = "-0.28em";
    if (!lines[1]) {
      g.font = sans;
      g.wordSpacing = "0px";
    }
    const one = lines[1] ? `${lines[0]}  ${lines[1]}` : lines[0];
    if (g.measureText(one).width < room) g.fillText(one, 0, 0.5);
    else put(lines[1], mono, 0.5);
  }
  g.restore();
}

/** Which part lies under a point. */
export function hit(sheet: Sheet, f: Frame, x: number, y: number, bar: boolean): number | null {
  const l = (x - f.ox) / f.scale;
  const w = (y - f.oy) / f.scale;
  const i = sheet.placed.findIndex(
    ({ rect: r }) => l >= r.x && l <= r.x + r.l && (bar || (w >= r.y && w <= r.y + r.w)),
  );
  return i < 0 ? null : i;
}
