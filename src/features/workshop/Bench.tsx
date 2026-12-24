// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useDark } from "@/components/Board";
import { fit } from "@/components/drawing";
import { isDark, wood } from "@/lib/grain";
import type { Lying, MaterialPlan, Plan, Sheet, Unit } from "@/lib/ipc";
import { pair, show } from "@/lib/units";

export type State = { spoiled: boolean; good: string } | undefined;

/** The real pieces of one sheet, apart from each other, each one a button. */
export function Bench({
  plan,
  m,
  sheet,
  seed,
  unit,
  pieces,
  state,
  tag,
  picked,
  onPick,
}: {
  plan: Plan;
  m: MaterialPlan;
  sheet: Sheet;
  seed: number;
  unit: Unit;
  pieces: Lying[];
  state: (p: Lying) => State;
  /** Number to write on a piece in the new plan. */
  tag: (p: Lying) => string | undefined;
  picked: (p: Lying) => boolean;
  onPick?: (p: Lying) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const night = useDark();
  const bar = m.material.kind === "length";
  const dark = isDark(m.material.finish);
  useLayoutEffect(() => {
    const el = host.current;
    if (!el) return;
    const read = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    read();
    const o = new ResizeObserver(read);
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const f = fit(sheet, Math.max(1, size.w), Math.max(1, size.h), 24, bar);
  const high = bar ? Math.min(140, size.h - 48) : sheet.width * f.scale;
  const top = bar ? (size.h - high) / 2 : f.oy;
  // Strips off the edges lie there too, but nobody has anything to say about them.
  const strip = (p: Lying) =>
    typeof p.part !== "number" && !p.busy && (p.rect.l < 20e6 || (!bar && p.rect.w < 20e6));
  // A hair more room between pieces than the saw left, so that they read as pieces.
  const gap = 1.5;
  const box = ({ rect: r }: Lying) => ({
    x: f.ox + r.x * f.scale + gap,
    y: bar ? top : top + r.y * f.scale + gap,
    w: Math.max(1, r.l * f.scale - 2 * gap),
    h: bar ? high : Math.max(1, r.w * f.scale - 2 * gap),
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: drawn again when the pieces, the space or the light change
  useEffect(() => {
    const c = canvas.current;
    const g = c?.getContext("2d");
    if (!c || !g || !size.w) return;
    const ratio = window.devicePixelRatio || 1;
    c.width = Math.round(size.w * ratio);
    c.height = Math.round(size.h * ratio);
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    const w = wood(m.material.finish, seed, false, bar ? 20 : sheet.length / sheet.width);
    const long = sheet.length * f.scale;
    for (const p of pieces) {
      const b = box(p);
      g.save();
      g.fillStyle = night ? "rgba(0,0,0,0.5)" : "rgba(38,28,14,0.24)";
      g.fillRect(b.x + 1.5, b.y + 2.5, b.w, b.h);
      g.beginPath();
      g.rect(b.x, b.y, b.w, b.h);
      g.clip();
      if (m.material.grain === "width" && !bar) {
        g.translate(f.ox, top + high);
        g.rotate(-Math.PI / 2);
        g.drawImage(w, 0, 0, high, long);
      } else g.drawImage(w, f.ox, top, long, high);
      g.restore();
    }
  }, [pieces, size, night, seed, m, sheet]);
  return (
    <div ref={host} className="relative size-full overflow-hidden">
      <canvas ref={canvas} aria-hidden className="absolute inset-0 size-full" />
      {pieces
        .filter((p) => !strip(p))
        .map((p) => {
          const b = box(p);
          const s = state(p);
          const no = tag(p);
          const q = typeof p.part !== "number" ? undefined : sheet.placed[p.part];
          const part = q && plan.parts.find((x) => x.id === q.partId);
          const name = part
            ? `${part.label || "Part"}${part.qty > 1 ? `, ${q.copy} of ${part.qty}` : ""}`
            : p.busy
              ? "More cuts to come"
              : "Leftover";
          const measure = bar ? show(p.rect.l, unit) : pair(p.rect.l, p.rect.w, unit);
          const roomy = b.w > 74 && b.h > 36;
          const headline = s?.spoiled ? "Spoiled" : s ? "Damaged" : name;
          const shown = s && !s.spoiled ? s.good : measure;
          // Starts with what can be read on the piece, so that both can be said to a voice control.
          const words = `${no ? `${no}, ` : ""}${headline} ${shown}${s ? `, ${name} ${measure}` : ""}${no ? ". Write the number on it" : ""}`;
          return (
            <button
              key={`${p.rect.x}/${p.rect.y}/${p.rect.l}/${p.rect.w}`}
              type="button"
              disabled={!onPick}
              aria-pressed={picked(p)}
              aria-label={words}
              title={words}
              className={`piece ${dark ? "text-[#f7ecdd]" : "text-[#262019]"} ${s?.spoiled ? "piece-lost" : ""} ${picked(p) ? "piece-on" : ""}`}
              style={{
                left: b.x,
                top: b.y,
                width: b.w,
                height: b.h,
                fontSize: Math.max(13, Math.min(20, b.w / 16, b.h / 9)),
              }}
              onClick={() => onPick?.(p)}
            >
              {no ? (
                <b className="num bg-chalk px-2 text-[clamp(16px,2vw,26px)] text-on-chalk leading-[1.35]">
                  {no}
                </b>
              ) : (
                roomy && (
                  <>
                    <span className="max-w-full truncate font-semibold">{headline}</span>{" "}
                    <span className="num max-w-full truncate">{shown}</span>
                  </>
                )
              )}
            </button>
          );
        })}
    </div>
  );
}
