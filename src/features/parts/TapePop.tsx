// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Popover } from "@base-ui/react/popover";
import type { KeyboardEvent } from "react";
import { TapeMark } from "@/components/marks";
import { Button } from "@/components/ui/basics";
import { Pick } from "@/components/ui/inputs";
import type { Edges, Tape } from "@/lib/ipc";
import { go } from "@/lib/store";

const SIDES = ["l1", "l2", "w1", "w2"] as const;
const NAMES = { l1: "Top long side", l2: "Bottom long side", w1: "Left short side", w2: "Right short side" };

/** Pick a tape, then click the sides that get it. */
export function TapePop({
  edges: e,
  tapes,
  onEdges,
  disabled,
  label,
  className,
  onKeyDown,
  cell,
}: {
  edges: Edges;
  tapes: Tape[];
  onEdges: (e: Edges) => void;
  disabled?: boolean;
  label: string;
  className: string;
  onKeyDown?: (e: KeyboardEvent<HTMLElement>) => void;
  cell?: string;
}) {
  const now = e.l1 ?? e.l2 ?? e.w1 ?? e.w2 ?? tapes[0]?.id ?? "";
  const any = SIDES.some((s) => e[s]);
  const side = (s: (typeof SIDES)[number], box: string) => (
    <button
      type="button"
      aria-label={NAMES[s]}
      aria-pressed={Boolean(e[s])}
      title={tapes.find((t) => t.id === e[s])?.name ?? NAMES[s]}
      className={`absolute ${box} border border-edge ${e[s] ? "border-chalk bg-chalk" : "bg-film hover:bg-chalk-wash"}`}
      onClick={() => onEdges({ ...e, [s]: e[s] ? null : now })}
    />
  );
  const fill = (on: (typeof SIDES)[number][]) =>
    onEdges({
      l1: on.includes("l1") ? now : null,
      l2: on.includes("l2") ? now : null,
      w1: on.includes("w1") ? now : null,
      w2: on.includes("w2") ? now : null,
    });
  return (
    <Popover.Root>
      <Popover.Trigger
        disabled={disabled}
        aria-label={label}
        title={label}
        data-cell={cell}
        onKeyDown={onKeyDown}
        className={`${className} ${any ? "" : "text-pencil"}`}
      >
        <TapeMark edges={e} />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner sideOffset={4} align="center" className="z-50">
          <Popover.Popup aria-label="Edge tape" className="popup w-[288px] p-3">
            {tapes.length === 0 ? (
              <>
                <p>No edge tape yet. Add the ones you use to the stock room.</p>
                <Button className="mt-2" onClick={() => void go("room")}>
                  Open the stock room
                </Button>
              </>
            ) : (
              <>
                <Pick
                  label="Tape"
                  value={now}
                  options={tapes.map((t) => ({ value: t.id, label: t.name }))}
                  onValue={(id) =>
                    onEdges({
                      l1: e.l1 && id,
                      l2: e.l2 && id,
                      w1: e.w1 && id,
                      w2: e.w2 && id,
                    })
                  }
                />
                <div className="relative mx-auto my-3 h-[104px] w-[200px]">
                  <span className="absolute inset-[18px] flex items-center justify-center border border-rule text-pencil text-sm">
                    Click a side
                  </span>
                  {side("l1", "top-0 right-[18px] left-[18px] h-[14px]")}
                  {side("l2", "right-[18px] bottom-0 left-[18px] h-[14px]")}
                  {side("w1", "top-[18px] bottom-[18px] left-0 w-[14px]")}
                  {side("w2", "top-[18px] right-0 bottom-[18px] w-[14px]")}
                </div>
                <div className="flex justify-between gap-1">
                  <Button onClick={() => fill([...SIDES])}>All</Button>
                  <Button onClick={() => fill(["l1"])}>One long</Button>
                  <Button onClick={() => fill(["l1", "l2"])}>Both long</Button>
                  <Button onClick={() => fill([])}>None</Button>
                </div>
              </>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
