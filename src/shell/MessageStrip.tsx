// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { TriangleAlert, X } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/basics";
import { dropNote, useApp } from "@/lib/store";

/** Messages have a place of their own below the work, so they never cover it. */
export function MessageStrip({ children }: { children: ReactNode }) {
  const n = useApp((s) => s.notes.at(-1));
  const more = useApp((s) => s.notes.length - 1);
  return (
    <footer className="flex min-h-[30px] shrink-0 items-center border-rule border-t bg-sheet pl-3 text-pencil">
      <div aria-live="polite" className={n ? "flex min-w-0 grow items-center gap-2" : "contents"}>
        {n && (
          <>
            {n.bad && <TriangleAlert size={14} className="shrink-0 text-red" aria-hidden />}
            <span
              data-copy
              data-note
              role={n.bad ? "alert" : "status"}
              title={n.text}
              className={`line-clamp-2 min-w-0 break-words py-1 ${n.bad ? "text-red" : "text-graphite"}`}
            >
              {n.text}
            </span>
            {n.action && (
              <Button
                look="quiet"
                className="!h-[24px] text-chalk underline underline-offset-2"
                onClick={() => {
                  n.action?.run();
                  dropNote(n.id);
                }}
              >
                {n.action.label}
              </Button>
            )}
            <span className="ml-auto flex shrink-0 items-center pr-1">
              {more > 0 && <span className="mr-1 text-sm">{more} more</span>}
              <Button
                look="quiet"
                icon={X}
                className="!h-[24px]"
                aria-label="Dismiss"
                onClick={() => dropNote(n.id)}
              />
            </span>
          </>
        )}
      </div>
      {!n && children}
    </footer>
  );
}
