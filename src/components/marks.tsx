// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Edges, PartGrain } from "@/lib/ipc";

/** Which way the grain runs on a part lying with its length across. */
export function GrainMark({ grain, size = 18 }: { grain: PartGrain; size?: number }) {
  return (
    <svg
      width={size}
      height={(size * 14) / 18}
      viewBox="0 0 18 14"
      fill="none"
      stroke="currentColor"
      aria-hidden
    >
      <path d="M.75.75h16.5v12.5H.75z" strokeWidth="1" opacity=".55" />
      {grain === "length" && (
        <path d="M3 4.2c3-1 5 1 12 0M3 7c4-1 7 1 12 0M3 9.8c3-1 6 1 12 0" strokeWidth="1.3" />
      )}
      {grain === "width" && (
        <path d="M5 2.8c-1 3 1 5 0 8.4M9 2.8c-1 3 1 5 0 8.4M13 2.8c-1 3 1 5 0 8.4" strokeWidth="1.3" />
      )}
      {grain === "any" && <path d="M5.5 7h7M10.5 5l2 2-2 2M7.5 5l-2 2 2 2" strokeWidth="1.2" />}
    </svg>
  );
}

/** A part with its taped sides drawn bold. */
export function TapeMark({ edges: e, size = 20 }: { edges: Edges; size?: number }) {
  return (
    <svg
      width={size}
      height={(size * 14) / 20}
      viewBox="0 0 20 14"
      fill="none"
      stroke="currentColor"
      aria-hidden
    >
      <path d="M2.5 2.5h15v9h-15z" strokeWidth="1" opacity=".45" />
      {e.l1 && <path d="M1.5 2h17" strokeWidth="2.4" />}
      {e.l2 && <path d="M1.5 12h17" strokeWidth="2.4" />}
      {e.w1 && <path d="M2 1.5v11" strokeWidth="2.4" />}
      {e.w2 && <path d="M18 1.5v11" strokeWidth="2.4" />}
    </svg>
  );
}
