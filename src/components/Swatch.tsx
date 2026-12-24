// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useRef } from "react";
import { wood } from "@/lib/grain";
import type { Finish } from "@/lib/ipc";

export function Swatch({ finish, w = 28, h = 16 }: { finish: Finish; w?: number; h?: number }) {
  const c = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const g = c.current?.getContext("2d");
    if (!g || !c.current) return;
    c.current.width = w * 2;
    c.current.height = h * 2;
    g.drawImage(wood(finish, 2, true, 2), 0, 0, 260 * 0.7, 130 * 0.7, 0, 0, w * 2, h * 2);
  }, [finish, w, h]);
  return (
    <canvas
      ref={c}
      aria-hidden
      style={{ width: w, height: h }}
      className="shrink-0 outline outline-1 outline-edge"
    />
  );
}
