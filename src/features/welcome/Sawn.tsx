// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useMemo } from "react";
import { Board } from "@/components/Board";
import type { Unit } from "@/lib/ipc";
import { usePlay } from "@/lib/play";
import { demo } from "./demo";

/** The signature on its own: a board being cut to parts. */
export function Sawn({ unit }: { unit: Unit }) {
  const d = useMemo(() => demo(unit), [unit]);
  const { step, play } = usePlay(d.sheet.cuts, true);
  useEffect(() => {
    const t = setTimeout(play, 500);
    return () => clearTimeout(t);
  }, [play]);
  return (
    <div className="min-w-0 border-rule border-l bg-film p-6">
      <Board
        {...d}
        seed={3}
        unit={unit}
        step={step}
        chalk
        pad={12}
        label="A sheet of oak being cut into the parts of a small cabinet"
        className="size-full"
      />
    </div>
  );
}
