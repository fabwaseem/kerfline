// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { FileDown, LayoutTemplate, Printer, Redo2, RotateCcw, Undo2 } from "lucide-react";
import { Button } from "@/components/ui/basics";
import { TextInput } from "@/components/ui/inputs";
import { Drop } from "@/components/ui/overlay";
import { Costs } from "@/features/costs/Costs";
import { Parts } from "@/features/parts/Parts";
import { PlanView } from "@/features/plan/PlanView";
import { ago, allSheets, count, percent, shares } from "@/lib/format";
import { edit, pieces, plan, redo, reopen, type Tab, undo, useApp } from "@/lib/store";
import { exportAs } from "@/shell/Palette";

const TABS: [Tab, string, string][] = [
  ["parts", "Parts", "F6"],
  ["plan", "Plan", "F7"],
  ["costs", "Costs", "F8"],
];

export function JobPage() {
  const open = useApp((s) => s.open);
  const tab = useApp((s) => s.tab);
  const past = useApp((s) => s.past.length);
  const future = useApp((s) => s.future.length);
  const long = useApp((s) => s.planning?.long ?? false);
  if (!open) return null;
  const { job, plan: p, cutAt } = open;
  const locked = cutAt !== null;
  return (
    <>
      <div className="on-ply flex h-[40px] shrink-0 items-center gap-1 bg-ply px-3 text-ply-ink">
        <TextInput
          value={job.name}
          onValue={(name) => edit((j) => ({ ...j, name }))}
          disabled={locked}
          aria-label="Job name"
          placeholder="Name this job"
          title={job.name}
          className="h-[28px] w-[clamp(130px,19vw,320px)] min-w-0 rounded-sm border border-transparent bg-transparent px-2 font-bold text-lg text-ellipsis placeholder:text-ply-soft hover:border-ply-line focus:border-ply-ink focus:bg-sheet focus:text-graphite focus:outline-none"
        />
        <TextInput
          value={job.client}
          onValue={(client) => edit((j) => ({ ...j, client }))}
          disabled={locked}
          aria-label="Client"
          placeholder="Client"
          title={job.client}
          className="h-[28px] w-[clamp(110px,16vw,340px)] min-w-0 rounded-sm border border-transparent bg-transparent px-2 text-ply-soft text-ellipsis placeholder:text-ply-soft hover:border-ply-line focus:border-ply-ink focus:bg-sheet focus:text-graphite focus:outline-none"
        />
        <div role="tablist" aria-label="Job" className="ml-2 flex h-full self-end">
          {TABS.map(([t, label]) => (
            <button
              key={t}
              id={`tab-${t}`}
              type="button"
              role="tab"
              aria-selected={tab === t}
              aria-controls="tab-panel"
              tabIndex={tab === t ? 0 : -1}
              className={`relative px-4 hover:bg-ply-deep ${tab === t ? "font-semibold" : "text-ply-soft"}`}
              onClick={() => useApp.setState({ tab: t })}
              onKeyDown={(e) => {
                const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
                if (!d) return;
                const i = (TABS.findIndex(([x]) => x === t) + d + 3) % 3;
                const next = TABS[i];
                if (!next) return;
                useApp.setState({ tab: next[0] });
                document.getElementById(`tab-${next[0]}`)?.focus();
              }}
            >
              {label}
              {tab === t && <span className="absolute inset-x-3 bottom-0 h-[3px] bg-ply-ink" />}
            </button>
          ))}
        </div>
        <span className="ml-auto" />
        <Button
          look="quiet"
          icon={Undo2}
          hint="Undo"
          keys="Ctrl+Z"
          disabled={!past || locked}
          onClick={undo}
        />
        <Button
          look="quiet"
          icon={Redo2}
          hint="Redo"
          keys="Ctrl+Y"
          disabled={!future || locked}
          onClick={redo}
        />
        <Button
          look="quiet"
          icon={LayoutTemplate}
          hint="Add a cabinet, shelf or drawer"
          keys="Ctrl+T"
          disabled={locked}
          onClick={() => useApp.setState({ dialog: { kind: "template" } })}
        />
        <Drop
          align="end"
          trigger={<Button look="quiet" icon={FileDown} aria-label="Export" title="Export" />}
          acts={[
            {
              label: "Parts list",
              note: "CSV for a spreadsheet",
              run: () => exportAs("parts"),
              off: !job.parts.length,
            },
            { label: "Cut list", note: "CSV, every cut in order", run: () => exportAs("cuts"), off: !p },
            { label: "Shopping list", note: "CSV", run: () => exportAs("shopping"), off: !p },
            {
              label: "Sheets with parts and cuts",
              note: "DXF for CAD and CNC",
              run: () => exportAs("dxf"),
              off: !p,
            },
            {
              label: "Page for a phone at the saw",
              note: "One file that works without a network",
              run: () => exportAs("workshop"),
              off: !p,
            },
          ]}
        />
        <Button
          look="quiet"
          icon={Printer}
          hint="Print diagrams, labels or the quote"
          keys="Ctrl+P"
          disabled={!p}
          onClick={() => useApp.setState({ dialog: { kind: "print" } })}
        />
        {locked ? (
          <Button icon={RotateCcw} className="ml-1" onClick={() => void reopen()}>
            Reopen
          </Button>
        ) : (
          <Button
            look="main"
            className="ml-1 w-[96px]"
            hint="Work out the cuts"
            keys="Ctrl+Enter"
            busy={long}
            onClick={() => {
              useApp.setState({ tab: "plan" });
              void plan(6);
            }}
          >
            {long ? "Planning" : "Plan cuts"}
          </Button>
        )}
      </div>
      <div className="ply-edge" />
      <main className="min-h-0 grow">
        <div id="tab-panel" role="tabpanel" aria-labelledby={`tab-${tab}`} className="h-full">
          {tab === "parts" ? (
            <Parts key={open.id} />
          ) : tab === "plan" ? (
            <PlanView key={open.id} />
          ) : (
            <Costs key={open.id} />
          )}
        </div>
      </main>
    </>
  );
}

/** What the plan comes to, or why there is none. */
export function JobStatus() {
  const open = useApp((s) => s.open);
  const planning = useApp((s) => s.planning);
  const halted = useApp((s) => s.halted);
  if (!open) return null;
  if (halted)
    return (
      <span role="alert" className="text-red">
        {halted}
      </span>
    );
  if (planning)
    return (
      <span className="flex items-center gap-3">
        <span className="h-[3px] w-[120px] bg-rule">
          <span className="block h-full bg-chalk" style={{ width: `${Math.round(planning.share * 100)}%` }} />
        </span>
        Looking for a better plan
        {planning.material && ` in ${planning.material}`}
      </span>
    );
  const n = pieces(open.job);
  const lines = open.job.parts.length;
  if (!open.plan) return <span>{n ? count(n, "part") : "No parts yet"}</span>;
  const s = allSheets(open.plan);
  const lost = open.plan.materials.reduce((a, m) => a + m.unplaced.reduce((b, u) => b + u.qty, 0), 0);
  if (open.fits && !s.length) return <span className="text-red">{count(lost, "part")} not placed</span>;
  return (
    <span className="flex min-w-0 gap-4 overflow-hidden whitespace-nowrap">
      <span>
        {count(n, "part")} in {count(lines, "line")}
      </span>
      {open.fits ? (
        <>
          <span>{percent(shares(s).used)} of the stock used</span>
          {lost > 0 && <span className="text-red">{count(lost, "part")} not placed</span>}
          <span title="A second program saws every sheet on paper and compares each part with your list.">
            Every cut checked
          </span>
          <span className="truncate">
            Planned {ago(open.plan.madeAt).replace(/^[TY]/, (x) => x.toLowerCase())}
          </span>
        </>
      ) : (
        <span>The plan is older than the parts</span>
      )}
    </span>
  );
}
