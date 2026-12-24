// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Board } from "@/components/Board";
import { count, missing, origin, percent, shares } from "@/lib/format";
import type { MaterialPlan } from "@/lib/ipc";
import { useApp } from "@/lib/store";
import { pair } from "@/lib/units";

/** The plan beside the list, redrawn as parts are typed. */
export function PlanStrip() {
  const open = useApp((s) => s.open);
  const planning = useApp((s) => s.planning !== null);
  if (!open) return null;
  const { plan, fits } = open;
  const show = (material: number, sheet: number) =>
    useApp.setState({ tab: "plan", pick: { material, sheet } });
  const useful = plan?.materials.filter((m) => m.sheets.length || m.unplaced.length) ?? [];
  return (
    <aside
      aria-label="Plan"
      className="flex w-[clamp(210px,22vw,320px)] shrink-0 flex-col overflow-y-auto border-rule border-l bg-film px-3 py-2"
    >
      {!plan || useful.length === 0 ? (
        <div className="py-1 text-pencil">
          <p className="font-semibold text-graphite">The cuts appear here</p>
          <p className="mt-1">
            Give a part its length, width and material. Kerfline plans again after every change.
          </p>
        </div>
      ) : (
        <div className={fits && !planning ? "" : "opacity-55"}>
          {plan.materials.map((m, i) => (
            <section key={m.material.id || i} className="mb-4">
              <h2 className="flex items-baseline gap-2">
                <span className="min-w-0 truncate font-semibold" title={m.material.name}>
                  {m.material.name || "No material"}
                </span>
              </h2>
              {m.sheets.length > 0 && (
                <p className="mb-1.5 text-pencil text-sm">
                  {count(m.sheets.length, m.material.kind === "sheet" ? "sheet" : "length")},{" "}
                  {percent(shares(m.sheets).used)} used
                  {m.proven && ", fewest possible"}
                </p>
              )}
              <Lost m={m} />
              <div className={m.material.kind === "sheet" ? "grid grid-cols-2 gap-1.5" : "grid gap-1"}>
                {m.sheets.slice(0, 24).map((s, n) => (
                  <button
                    // biome-ignore lint/suspicious/noArrayIndexKey: a sheet is known by its number
                    key={n}
                    type="button"
                    title={`Number ${n + 1}${origin(s) ? `, ${origin(s)}` : ""}, ${pair(s.length, s.width, open.job.unit)}`}
                    className="outline-offset-2 hover:outline-2 hover:outline-chalk"
                    onClick={() => show(i, n)}
                  >
                    <Board
                      plan={plan}
                      m={m}
                      sheet={s}
                      seed={i * 3 + n}
                      unit={open.job.unit}
                      step={null}
                      small
                      label={`${m.material.name} ${n + 1}`}
                      className={m.material.kind === "sheet" ? "aspect-[2/1]" : "h-[16px]"}
                    />
                  </button>
                ))}
              </div>
              {m.sheets.length > 24 && (
                <button type="button" className="mt-1 text-chalk underline" onClick={() => show(i, 24)}>
                  {m.sheets.length - 24} more
                </button>
              )}
            </section>
          ))}
        </div>
      )}
    </aside>
  );
}

/** Parts that found no place, with the reason. */
export function Lost({ m, all }: { m: MaterialPlan; all?: boolean }) {
  const parts = useApp((s) => s.open?.plan?.parts);
  if (!m.unplaced.length) return null;
  return (
    <div role="alert" className="mb-2 bg-red-wash px-2 py-1.5 text-red">
      <p className="font-semibold">{count(missing(m), "part")} not placed</p>
      <ul>
        {m.unplaced.slice(0, all ? 50 : 3).map((u) => (
          <li key={u.partId} className="mt-0.5">
            {parts?.find((p) => p.id === u.partId)?.label || "Unnamed part"}
            {u.qty > 1 && ` (${u.qty})`}: {u.reason}
          </li>
        ))}
      </ul>
      {!all && m.unplaced.length > 3 && <p>and {m.unplaced.length - 3} more</p>}
    </div>
  );
}
