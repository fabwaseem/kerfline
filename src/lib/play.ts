// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useCallback, useEffect, useRef, useState } from "react";
import type { Cut } from "./ipc";

export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Time one cut takes on screen: long cuts take longer, as at the saw. */
const time = (c: Cut) => {
  const mm = (c.axis === "across" ? c.piece.w : c.piece.l) / 1e6;
  return 260 + Math.min(900, mm * 0.42);
};

/** Runs the saw through the cuts. `step` counts finished cuts, the running one as a fraction. */
export function usePlay(cuts: Cut[], loop = false) {
  const [step, setStep] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const at = useRef<number>(0);
  const go = useCallback((n: number | null) => {
    setPlaying(false);
    at.current = n ?? 0;
    setStep(n);
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another sheet starts from the whole plan
  useEffect(() => go(null), [cuts, go]);
  const play = useCallback(() => {
    if (at.current >= cuts.length) at.current = 0;
    setStep(at.current);
    setPlaying(true);
  }, [cuts]);
  useEffect(() => {
    if (!playing) return;
    if (still()) {
      const t = setInterval(() => {
        at.current = Math.min(cuts.length, Math.floor(at.current) + 1);
        setStep(at.current);
        if (at.current >= cuts.length) setPlaying(false);
      }, 700);
      return () => clearInterval(t);
    }
    let last = performance.now();
    let rest = 0;
    let id = requestAnimationFrame(function tick(now) {
      const gone = Math.min(60, now - last);
      last = now;
      if (rest > 0) rest -= gone;
      else {
        const i = Math.floor(at.current);
        const c = cuts[i];
        if (!c) {
          if (!loop) return setPlaying(false);
          at.current = 0;
          rest = 1400;
        } else {
          const next = at.current + gone / time(c);
          if (next >= i + 1) {
            at.current = i + 1;
            rest = i + 1 >= cuts.length && loop ? 2600 : 120;
          } else at.current = next;
        }
        setStep(at.current);
      }
      id = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(id);
  }, [playing, cuts, loop]);
  return { step, playing, play, pause: () => setPlaying(false), go };
}
