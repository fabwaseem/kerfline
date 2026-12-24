// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ArrowLeft, Check, ChevronLeft, ChevronRight, Smartphone, TriangleAlert, Undo2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Board } from "@/components/Board";
import { Button } from "@/components/ui/basics";
import { doneOn, frees, lost, queue, sheetKey, word } from "@/lib/cuts";
import { count, origin } from "@/lib/format";
import { api } from "@/lib/ipc";
import { mod } from "@/lib/os";
import { still } from "@/lib/play";
import { finish, flush, progress, useApp } from "@/lib/store";
import { pair, show } from "@/lib/units";
import { exportAs } from "@/shell/Palette";
import { Rescue } from "./Rescue";

/** For reading from the saw: one cut at a time, ticked off with the space bar. */
export function Workshop() {
  const open = useApp((s) => s.open);
  const pick = useApp((s) => s.pick);
  const rescue = useApp((s) => s.rescue);
  const plan = open?.plan;
  const all = plan ? queue(plan) : [];
  const first = all.findIndex((q) => open && doneOn(open, q.m, q.sheet) < q.s.cuts.length);
  const [at, setAt] = useState(() => {
    const here = all.findIndex((q) => q.material === pick.material && q.sheet === pick.sheet);
    const q = all[here];
    // A sheet that is finished is not where anyone wants to start.
    return q && open && doneOn(open, q.m, q.sheet) < q.s.cuts.length ? here : Math.max(0, first);
  });
  const now = all[at] ?? all[0];
  const done = now && open ? doneOn(open, now.m, now.sheet) : 0;
  const cut = now?.s.cuts[done];
  const locked = open?.cutAt != null;
  const left = open ? all.filter((q) => doneOn(open, q.m, q.sheet) < q.s.cuts.length).length : 0;
  const [run, setRun] = useState(0);
  const timer = useRef(0);

  useEffect(() => {
    void api.stayAwake(true).catch(() => {});
    return () => {
      cancelAnimationFrame(timer.current);
      void api.stayAwake(false).catch(() => {});
    };
  }, []);
  // Leave to the same sheet in the plan.
  const [material, sheet] = [now?.material, now?.sheet];
  useEffect(() => {
    if (material !== undefined && sheet !== undefined) useApp.setState({ pick: { material, sheet } });
  }, [material, sheet]);

  if (!open || !plan || !now) return null;
  const { m, s } = now;
  const unit = open.job.unit;
  const bar = m.material.kind === "length";
  const key = sheetKey(m, now.sheet);
  const begun = plan.materials.some((x) => x.sheets.some((y, n) => y.closed || doneOn(open, x, n) > 0));
  const wrong = () => {
    if (!locked && begun && run === 0) void flush().then(() => useApp.setState({ rescue: "ask" }));
  };
  const leave = () => useApp.setState({ workshop: false, tab: "plan" });
  const move = (d: number) => {
    setRun(0);
    setAt((i) => Math.min(all.length - 1, Math.max(0, i + d)));
  };
  const tick = () => {
    if (locked || !cut || run > 0) return;
    if (still()) return void progress(key, done + 1);
    const from = performance.now();
    const go = (t: number) => {
      const x = Math.min(1, (t - from) / 380);
      setRun(x);
      if (x < 1) timer.current = requestAnimationFrame(go);
      else {
        void progress(key, done + 1);
        setRun(0);
      }
    };
    timer.current = requestAnimationFrame(go);
  };
  const back = () => !locked && done > 0 && run === 0 && void progress(key, done - 1);
  const names = cut ? frees(plan, s, cut) : [];
  const missing = lost(plan);
  const over = left === 0;
  if (rescue)
    return (
      <main aria-label="Workshop mode" className="flex min-h-0 grow flex-col bg-film">
        <div className="ply-edge" />
        <Rescue
          start={[now.material, now.sheet]}
          rest={rescue === "rest"}
          onDone={(next) => {
            useApp.setState({ rescue: null });
            const p = useApp.getState().open?.plan;
            const to =
              next && p ? queue(p).findIndex((q) => q.material === next[0] && q.sheet === next[1]) : -1;
            if (to >= 0) setAt(to);
          }}
        />
      </main>
    );
  return (
    <main
      ref={(el) => {
        if (el && !el.contains(document.activeElement)) el.focus();
      }}
      tabIndex={-1}
      aria-label="Workshop mode"
      className="flex min-h-0 grow flex-col bg-film outline-none"
      onKeyDown={(e) => {
        const on = (e.target as HTMLElement).tagName === "BUTTON";
        if (e.key === " " || (e.key === "Enter" && !on)) {
          if (!cut && at < all.length - 1) move(1);
          else tick();
        } else if (e.key === "Backspace") back();
        else if (e.key === "ArrowRight") move(1);
        else if (e.key === "ArrowLeft") move(-1);
        else if (e.key.toLowerCase() === "w" && !mod(e) && !e.altKey) wrong();
        else if (e.key === "Escape") leave();
        else return;
        e.preventDefault();
      }}
      // The space bar ticks a cut wherever the focus is.
      onKeyUp={(e) => e.key === " " && e.preventDefault()}
    >
      <div className="ply-edge" />
      <div className="flex h-[56px] shrink-0 items-center gap-3 border-rule border-b bg-sheet px-4">
        <Button icon={ArrowLeft} className="!h-[36px]" onClick={leave} hint="Back to the plan" keys="Esc">
          Plan
        </Button>
        <Button
          icon={ChevronLeft}
          className="!size-[36px]"
          hint="Sheet before"
          keys="←"
          disabled={at === 0}
          onClick={() => move(-1)}
        />
        <div className="min-w-0 text-[20px] leading-[24px]">
          <b className="font-bold">
            {bar ? "Length" : "Sheet"} {now.sheet + 1} of {m.sheets.length}
          </b>
          <span className="num ml-4">{pair(s.length, s.width, unit)}</span>
          {origin(s) && <span className="ml-4 font-semibold text-chalk">{origin(s)}</span>}
        </div>
        <span className="min-w-0 grow truncate text-[20px] text-pencil">{m.material.name}</span>
        <Button
          icon={ChevronRight}
          className="!size-[36px]"
          hint="Next sheet"
          keys="→"
          disabled={at === all.length - 1}
          onClick={() => move(1)}
        />
        <Button
          icon={Smartphone}
          className="!size-[36px]"
          hint="Save a page for a phone at the saw. It works without a network"
          onClick={() => exportAs("workshop")}
        />
      </div>
      <div className="flex min-h-0 grow">
        <div className={`min-w-0 grow ${bar ? "flex items-center" : ""}`}>
          <Board
            plan={plan}
            m={m}
            sheet={s}
            seed={now.material * 3 + now.sheet}
            unit={unit}
            step={cut ? done + run : s.cuts.length}
            focus
            pad={24}
            label={`${m.material.name} with ${done} of ${s.cuts.length} cuts made`}
            className={bar ? "h-[200px] w-full" : "size-full"}
          />
        </div>
        <div className="flex w-[clamp(320px,34vw,620px)] shrink-0 flex-col overflow-y-auto border-rule border-l bg-sheet px-6 py-5">
          {cut ? (
            <>
              <p className="text-[24px] text-pencil leading-[30px]">
                Cut {done + 1} of {s.cuts.length}
              </p>
              <p className="mt-2 font-bold text-[clamp(28px,3.4vw,52px)] leading-[1.1]">{word(cut, bar)}</p>
              <p className="num mt-1 whitespace-nowrap font-semibold text-[clamp(56px,8vw,128px)] text-chalk leading-[1.05]">
                {show(cut.fence, unit)}
              </p>
              <p className="mt-1 text-[20px] text-pencil leading-[26px]">
                {cut.trim
                  ? "Off the edge, for a clean start"
                  : bar
                    ? "Set the stop to this length"
                    : `Fence setting. Saw ${cut.axis === "along" ? "along the length" : "across the width"} of the sheet.`}
              </p>
              <div className="mt-5 min-h-[64px] text-[clamp(20px,2vw,30px)] leading-[1.25]">
                {names.length > 0 && (
                  <>
                    <span className="text-pencil">Frees </span>
                    {names.join(" and ")}
                  </>
                )}
              </div>
            </>
          ) : (
            <>
              <p className="font-bold text-[clamp(28px,3.4vw,52px)] text-done leading-[1.1]">
                {over ? "Everything is cut" : `${bar ? "Length" : "Sheet"} done`}
              </p>
              <p className="mt-3 text-[20px] leading-[28px]">
                {locked
                  ? "This job is marked as cut."
                  : over
                    ? `Mark the job as cut to take the stock off the shelf and put the offcuts on the rack.${missing ? ` ${count(missing, "part")} had no place in the plan and still need stock.` : ""}`
                    : `${count(left, "more", "more")} to go.`}
              </p>
            </>
          )}
          <span className="grow" />
          <div className="mt-4 flex gap-3">
            <button
              type="button"
              disabled={done === 0 || locked}
              className="btn !h-[72px] !w-[84px] shrink-0"
              aria-label="Undo the last cut"
              title="Undo the last cut (Backspace)"
              onClick={back}
            >
              <Undo2 size={28} strokeWidth={1.6} aria-hidden />
            </button>
            {cut ? (
              <button
                type="button"
                className="btn btn-main !h-[72px] min-w-0 !shrink grow !text-[26px]"
                disabled={locked}
                onClick={tick}
              >
                <Check size={30} aria-hidden />
                Cut made
              </button>
            ) : over ? (
              <button
                type="button"
                className="btn btn-main !h-[72px] min-w-0 !shrink grow !text-[24px]"
                disabled={locked}
                onClick={() => void finish()}
              >
                Mark job as cut
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-main !h-[72px] min-w-0 !shrink grow !text-[26px]"
                onClick={() => {
                  setRun(0);
                  // The next one that is not finished, going round.
                  const next = [...all.keys()].map((i) => (at + 1 + i) % all.length);
                  const to = next.find((i) => {
                    const q = all[i];
                    return q && doneOn(open, q.m, q.sheet) < q.s.cuts.length;
                  });
                  if (to !== undefined) setAt(to);
                }}
              >
                Next {bar ? "length" : "sheet"}
                <ChevronRight size={30} aria-hidden />
              </button>
            )}
          </div>
          {!locked && (
            <Button
              icon={TriangleAlert}
              className="mt-3 !h-[44px] !text-[17px]"
              disabled={!begun}
              hint={begun ? "Plan the rest from the pieces on the bench" : "Tick a cut first"}
              keys="W"
              onClick={wrong}
            >
              Something went wrong
            </Button>
          )}
          <p className="mt-2 text-pencil">
            <b className="font-semibold">Space</b> cut made, <b className="font-semibold">Backspace</b> one
            back
          </p>
        </div>
      </div>
      <div
        className="h-[8px] shrink-0 bg-rule"
        role="progressbar"
        aria-label="Cuts made"
        aria-valuemin={0}
        aria-valuemax={s.cuts.length}
        aria-valuenow={done}
      >
        <div
          className="h-full bg-chalk"
          style={{ width: `${(100 * (done + run)) / Math.max(1, s.cuts.length)}%` }}
        />
      </div>
    </main>
  );
}
