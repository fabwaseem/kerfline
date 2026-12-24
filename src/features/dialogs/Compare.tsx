// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Channel } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/basics";
import { Modal } from "@/components/ui/overlay";
import { OBJECTIVES } from "@/features/plan/PlanView";
import { count, money } from "@/lib/format";
import { type Aim, api, code, message } from "@/lib/ipc";
import { flush, takeAim, useApp } from "@/lib/store";
import { close } from "@/shell/Dialogs";

/** Material against work: the same parts planned for each aim, side by side. */
export function Compare() {
  const id = useApp((s) => s.open?.id ?? "");
  const now = useApp((s) => s.open?.job.options.objective);
  const currency = useApp((s) => s.boot?.setup.currency ?? "EUR");
  const [aims, setAims] = useState<Aim[] | null>(null);
  const [share, setShare] = useState(0);
  const [bad, setBad] = useState("");
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    const on = new Channel<{ share: number | null; material: string; sheets: number }>();
    on.onmessage = (t) => alive.current && setShare(t.share ?? 0);
    let busy = false;
    const t = setTimeout(async () => {
      try {
        await flush();
        busy = true;
        const a = await api.compare(id, on);
        if (alive.current) setAims(a);
      } catch (e) {
        if (!alive.current) return;
        if (code(e) !== "stopped") setBad(message(e));
      } finally {
        busy = false;
      }
    });
    return () => {
      clearTimeout(t);
      alive.current = false;
      if (busy) void api.stopPlanning(true).catch(() => {});
    };
  }, [id]);
  const priced = aims?.some((a) => a.cost > 0);
  const best = (f: (a: Aim) => number, high = false) => {
    const all = (aims ?? []).filter((a) => a.missing === 0).map(f);
    return high ? Math.max(...all) : Math.min(...all);
  };
  const cols: [string, (a: Aim) => string, (a: Aim) => boolean][] = [
    ["Sheets", (a) => String(a.sheets), (a) => a.sheets === best((x) => x.sheets)],
    ...(priced
      ? ([["Stock", (a: Aim) => money(a.cost, currency), (a: Aim) => a.cost === best((x) => x.cost)]] as [
          string,
          (a: Aim) => string,
          (a: Aim) => boolean,
        ][])
      : []),
    [
      "Waste",
      (a) => `${((1000 - a.used - a.kept) / 10).toFixed(1)}%`,
      (a) => a.used + a.kept === best((x) => x.used + x.kept, true),
    ],
    ["Kept", (a) => `${(a.kept / 10).toFixed(1)}%`, () => false],
    ["Cuts", (a) => String(a.cuts), (a) => a.cuts === best((x) => x.cuts)],
    ["Fence moves", (a) => String(a.settings), (a) => a.settings === best((x) => x.settings)],
  ];
  return (
    <Modal title="Compare plans" width={760} onClose={close}>
      {bad ? (
        <p role="alert" className="text-red">
          {bad}
        </p>
      ) : !aims ? (
        <div role="status" className="py-3">
          <p>Planning the job four ways</p>
          <div className="mt-3 h-[4px] w-full bg-rule">
            <div className="h-full bg-chalk" style={{ width: `${Math.round(share * 100)}%` }} />
          </div>
        </div>
      ) : (
        <>
          <p className="mb-3 max-w-[64ch] text-pencil">
            Less waste often means more work at the saw. The best figure in each column is marked.
          </p>
          <table className="w-full border-collapse">
            <thead>
              <tr className="border-edge border-b text-pencil text-sm">
                <th className="py-1 text-left font-normal">Plan for</th>
                {cols.map(([h]) => (
                  <th key={h} className="px-2 py-1 text-right font-normal">
                    {h}
                  </th>
                ))}
                <th>
                  <span className="sr-only">Choose</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {aims.map((a, i) => {
                const o = OBJECTIVES.find((x) => x.value === a.objective);
                return (
                  <tr key={a.objective} className="border-rule border-b">
                    <th scope="row" className="py-2 text-left font-semibold">
                      {o?.label}
                      {a.missing > 0 && (
                        <span className="block font-normal text-red text-sm">
                          {count(a.missing, "part")} not placed
                        </span>
                      )}
                    </th>
                    {cols.map(([h, show, top]) => (
                      <td
                        key={h}
                        className={`px-2 text-right ${a.missing === 0 && top(a) ? "font-semibold" : ""}`}
                      >
                        {a.missing === 0 && top(a) && (
                          <span className="mr-1 text-done" title="Best">
                            ✓<span className="sr-only">Best: </span>
                          </span>
                        )}
                        {show(a)}
                      </td>
                    ))}
                    <td className="w-[86px] text-right">
                      <Button
                        data-first={i === 0 ? "" : undefined}
                        aria-label={`${a.objective === now ? "Keep" : "Use"} ${o?.label}`}
                        onClick={() => void takeAim(a.objective).then((ok) => ok && close())}
                      >
                        {a.objective === now ? "Keep" : "Use"}
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </>
      )}
    </Modal>
  );
}
