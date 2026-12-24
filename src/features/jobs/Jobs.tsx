// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useVirtualizer } from "@tanstack/react-virtual";
import { Combine, Copy, Ellipsis, FileInput, FolderOpen, Plus, Search, Trash2 } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { Blank, Bones, Button } from "@/components/ui/basics";
import { type Act, Drop, RightClick } from "@/components/ui/overlay";
import { ago, count } from "@/lib/format";
import { api, type Row } from "@/lib/ipc";
import { act, loadRows, newJob, openJob, removeJob, switchWorkspace, useApp } from "@/lib/store";

const STATES: Record<Row["state"], string> = {
  draft: "Not planned",
  planned: "Planned",
  cutting: "Being cut",
  cut: "Cut",
};
const COLS = "grid grid-cols-[34px_minmax(180px,1fr)_minmax(120px,0.7fr)_110px_80px_90px_110px_130px_40px]";

export function Jobs() {
  const rows = useApp((s) => s.rows);
  const sample = useApp((s) => s.boot?.prefs.sample ?? false);
  const [q, setQ] = useState("");
  const [chosen, setChosen] = useState<string[]>([]);
  const scroller = useRef<HTMLDivElement>(null);
  const shown = useMemo(() => {
    const t = q.toLowerCase().split(/\s+/).filter(Boolean);
    return (rows ?? []).filter((r) =>
      t.every((x) => `${r.name} ${r.client} ${STATES[r.state]}`.toLowerCase().includes(x)),
    );
  }, [rows, q]);
  const v = useVirtualizer({
    count: shown.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 36,
    overscan: 10,
  });
  if (!rows) return <Bones />;
  const importNew = () =>
    void act(async () => {
      const t = await api.chooseTable();
      if (!t) return;
      await newJob();
      useApp.setState({ dialog: { kind: "import", table: t } });
    });
  if (rows.length === 0)
    return (
      <Blank
        title="Start with a job"
        action={
          <>
            <Button look="main" icon={Plus} onClick={() => void newJob()}>
              New job
            </Button>
            <Button icon={FileInput} onClick={importNew}>
              Import a parts list
            </Button>
            {!sample && <Button onClick={() => void switchWorkspace(true)}>Open the sample workshop</Button>}
          </>
        }
      >
        A job is a list of parts. Type or paste their sizes and Kerfline works out how to cut them from your
        stock, with the saw cut and the grain taken into account.
      </Blank>
    );
  const acts = (r: Row): Act[] => [
    { label: "Open", icon: FolderOpen, keys: "Enter", run: () => void openJob(r.id) },
    {
      label: "Duplicate",
      icon: Copy,
      run: () =>
        void act(
          () => api.copyJob(r.id),
          () => void loadRows(),
        ),
    },
    "line",
    { label: "Delete", icon: Trash2, keys: "Del", run: () => void removeJob(r) },
  ];
  const toggle = (id: string) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));
  const join = () =>
    void act(
      () => api.joinJobs(chosen),
      (id) => void openJob(id, "parts"),
    );
  const move = (el: HTMLElement, d: number) => {
    const to = Number(el.dataset.index) + d;
    if (to < 0 || to >= shown.length) return;
    v.scrollToIndex(to);
    requestAnimationFrame(() =>
      scroller.current?.querySelector<HTMLElement>(`[data-index="${to}"]`)?.focus(),
    );
  };
  return (
    <div className="flex h-full flex-col">
      <div className="flex h-[44px] shrink-0 items-center gap-2 px-4">
        <h1 className="mr-2 font-bold text-lg">Jobs</h1>
        <div className="relative w-[240px]">
          <Search size={14} className="absolute top-[7px] left-2 text-pencil" aria-hidden />
          <input
            data-find
            className="field !pl-7"
            placeholder="Search jobs"
            aria-label="Search jobs"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setQ("");
              if (e.key === "ArrowDown")
                scroller.current?.querySelector<HTMLElement>("[data-index]")?.focus();
            }}
          />
        </div>
        <span className="ml-auto" />
        {chosen.length > 0 && (
          <span className="mr-2 flex items-center gap-2">
            <span aria-live="polite">{count(chosen.length, "job")} chosen</span>
            <Button
              icon={Combine}
              disabled={chosen.length < 2}
              hint="Makes one new job of them, so that they share sheets. The jobs themselves stay"
              onClick={join}
            >
              Cut together
            </Button>
            <Button look="quiet" onClick={() => setChosen([])}>
              Clear
            </Button>
          </span>
        )}
        <Button icon={FileInput} onClick={importNew}>
          Import a parts list
        </Button>
        <Button look="main" icon={Plus} hint="Start an empty job" keys="Ctrl+N" onClick={() => void newJob()}>
          New job
        </Button>
      </div>
      <div className={`${COLS} shrink-0 border-rule border-y bg-film pl-2 text-sm`}>
        <span />
        {["Job", "Client", "State", "Parts", "Sheets", "Used", "Changed"].map((h, i) => (
          <div key={h} className={`th ${i >= 3 && i <= 5 ? "justify-end" : ""} ${i === 6 ? "!pl-5" : ""}`}>
            {h}
          </div>
        ))}
      </div>
      <div
        ref={scroller}
        className="min-h-0 grow overflow-y-auto bg-sheet"
        aria-label="Jobs"
        role="grid"
        aria-multiselectable
      >
        <div role="rowgroup" style={{ height: v.getTotalSize() }} className="relative">
          {v.getVirtualItems().map((i) => {
            const r = shown[i.index];
            if (!r) return null;
            return (
              <RightClick key={r.id} acts={acts(r)}>
                <div
                  role="row"
                  aria-selected={chosen.includes(r.id)}
                  tabIndex={0}
                  data-index={i.index}
                  style={{ transform: `translateY(${i.start}px)` }}
                  className={`${COLS} absolute inset-x-0 h-[36px] items-center border-rule border-b pl-2 hover:bg-film focus-visible:bg-chalk-wash focus-visible:outline-offset-[-2px]`}
                  onClick={() => void openJob(r.id)}
                  onKeyDown={(e) => {
                    if (e.target !== e.currentTarget) return;
                    if (e.key === "Enter") void openJob(r.id);
                    else if (e.key === " ") toggle(r.id);
                    else if (e.key === "Delete") void removeJob(r);
                    else if (e.key === "ArrowDown") move(e.currentTarget, 1);
                    else if (e.key === "ArrowUp") move(e.currentTarget, -1);
                    else return;
                    e.preventDefault();
                  }}
                >
                  <span
                    role="gridcell"
                    className="flex h-full items-center pl-2"
                    onClick={(e) => e.stopPropagation()}
                    onKeyDown={(e) => e.stopPropagation()}
                  >
                    <input
                      type="checkbox"
                      className="size-[16px]"
                      aria-label={`Choose ${r.name || "Untitled job"}`}
                      checked={chosen.includes(r.id)}
                      onChange={() => toggle(r.id)}
                    />
                  </span>
                  <span role="gridcell" className="truncate px-2 font-semibold" title={r.name}>
                    {r.name || "Untitled job"}
                  </span>
                  <span role="gridcell" className="truncate px-2 text-pencil" title={r.client}>
                    {r.client}
                  </span>
                  <span
                    role="gridcell"
                    className={`px-2 ${r.state === "cut" ? "text-done" : r.state === "cutting" ? "text-chalk" : r.state === "draft" ? "text-pencil" : ""}`}
                  >
                    {STATES[r.state]}
                  </span>
                  <span role="gridcell" className="px-2 text-right">
                    {r.pieces}
                  </span>
                  <span role="gridcell" className="px-2 text-right">
                    {r.sheets || ""}
                  </span>
                  <span role="gridcell" className="px-2 text-right">
                    {r.sheets ? `${(r.used / 10).toFixed(1)}%` : ""}
                  </span>
                  <span role="gridcell" className="truncate pr-2 pl-5 text-pencil">
                    {ago(r.updated)}
                  </span>
                  <span
                    role="gridcell"
                    onClick={(e) => e.stopPropagation()}
                    onKeyDown={(e) => e.stopPropagation()}
                  >
                    <Drop
                      align="end"
                      trigger={<Button look="quiet" icon={Ellipsis} aria-label={`More for ${r.name}`} />}
                      acts={acts(r)}
                    />
                  </span>
                </div>
              </RightClick>
            );
          })}
        </div>
        {shown.length === 0 && <p className="px-4 py-4 text-pencil">No job matches “{q}”.</p>}
      </div>
      <p className="sr-only" aria-live="polite">
        {q && count(shown.length, "job")}
      </p>
    </div>
  );
}
