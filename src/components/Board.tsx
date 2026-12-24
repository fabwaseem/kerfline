// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { DARK, type Draw, draw, type Frame, fit, hit, LIGHT } from "./drawing";

const isDark = () => document.documentElement.dataset.theme === "dark";

/** True while the app is dark. */
export function useDark(): boolean {
  const [dark, setDark] = useState(isDark);
  useEffect(() => {
    const o = new MutationObserver(() => setDark(isDark()));
    o.observe(document.documentElement, { attributeFilter: ["data-theme"] });
    return () => o.disconnect();
  }, []);
  return dark;
}

let fonts: Promise<unknown> | undefined;
/** Canvas text waits for the fonts, or the first drawing would use another one. */
function useFonts() {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    fonts ??= Promise.all(
      ["600 13px Chivo", '500 13px "Chivo Mono"', '600 13px "Chivo Mono"'].map((f) => document.fonts.load(f)),
    );
    void fonts.then(() => setReady(true));
  }, []);
  return ready;
}

/** A sheet or bar that fills the space given to it. */
export function Board({
  pad = 0,
  zoom = 1,
  pan,
  label,
  onOver,
  className = "",
  ...d
}: Omit<Draw, "look"> & {
  pad?: number;
  zoom?: number;
  pan?: { x: number; y: number };
  label: string;
  onOver?: (part: number | null) => void;
  className?: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const frame = useRef<Frame | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const look = useDark() ? DARK : LIGHT;
  const ready = useFonts();
  const bar = d.m.material.kind === "length";

  useLayoutEffect(() => {
    const el = host.current;
    if (!el) return;
    const read = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    read();
    const o = new ResizeObserver(read);
    o.observe(el);
    return () => o.disconnect();
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: everything that is drawn, one by one, so that nothing else redraws
  useEffect(() => {
    const c = canvas.current;
    if (!c || !size.w || !size.h) return;
    const ratio = window.devicePixelRatio || 1;
    const [w, h] = [Math.round(size.w * ratio), Math.round(size.h * ratio)];
    if (c.width !== w) c.width = w;
    if (c.height !== h) c.height = h;
    const g = c.getContext("2d");
    if (!g) return;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.clearRect(0, 0, size.w, size.h);
    const base = fit(d.sheet, size.w, size.h, pad, bar);
    const f = {
      scale: base.scale * zoom,
      ox: size.w / 2 + (base.ox - size.w / 2) * zoom + (pan?.x ?? 0),
      oy: bar ? base.oy : size.h / 2 + (base.oy - size.h / 2) * zoom + (pan?.y ?? 0),
    };
    frame.current = f;
    if (ready || d.small) draw(g, { ...d, look }, f, bar ? size.h - pad * 2 : 0);
  }, [
    d.plan,
    d.m,
    d.sheet,
    d.seed,
    d.unit,
    d.step,
    d.over,
    d.small,
    d.focus,
    d.chalk,
    look,
    size,
    ready,
    bar,
    pad,
    zoom,
    pan?.x,
    pan?.y,
  ]);

  return (
    <div ref={host} className={`relative overflow-hidden ${className}`}>
      <canvas
        ref={canvas}
        role={label ? "img" : undefined}
        aria-label={label || undefined}
        aria-hidden={label ? undefined : true}
        className="absolute inset-0 size-full"
        onMouseMove={
          onOver &&
          ((e) => {
            const f = frame.current;
            if (f) onOver(hit(d.sheet, f, e.nativeEvent.offsetX, e.nativeEvent.offsetY, bar));
          })
        }
        onMouseLeave={onOver && (() => onOver(null))}
      />
    </div>
  );
}
