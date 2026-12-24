// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useVirtualizer } from "@tanstack/react-virtual";
import { CopyPlus, FileInput, LayoutTemplate, Search, Trash2, X } from "lucide-react";
import { type KeyboardEvent, memo, useEffect, useMemo, useRef, useState } from "react";
import { GrainMark } from "@/components/marks";
import { Button } from "@/components/ui/basics";
import { CountInput, Pick, SizeInput } from "@/components/ui/inputs";
import { Drop, RightClick } from "@/components/ui/overlay";
import { count } from "@/lib/format";
import { api, type Edges, type Material, type Part, type PartGrain, type Tape, type Unit } from "@/lib/ipc";
import { keyText, mod, OS } from "@/lib/os";
import { act, edit, editPart, go as openRoom, say, settle, useApp, warn } from "@/lib/store";
import { PlanStrip } from "./PlanStrip";
import { TapePop } from "./TapePop";

/** What was held during a click. */
type Held = { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean };

const NONE: Edges = { l1: null, l2: null, w1: null, w2: null };
const COLS = ["label", "qty", "length", "width", "material", "grain", "tape", "group", "note"];
const GRAINS: Record<PartGrain, string> = {
  length: "Grain along the length",
  width: "Grain along the width",
  any: "Grain does not matter",
};
const ORDER: PartGrain[] = ["length", "width", "any"];
const newId = () => crypto.randomUUID();

export function Parts() {
  const open = useApp((s) => s.open);
  const room = useApp((s) => s.room);
  const [draft, setDraft] = useState(newId);
  const [q, setQ] = useState("");
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const anchor = useRef<string | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const parts = open?.job.parts ?? [];
  const locked = open?.cutAt != null;
  const materials = room?.materials ?? [];
  const tapes = room?.tapes ?? [];
  const unit = open?.job.unit ?? "mm";

  const shown = useMemo(() => {
    const t = q.toLowerCase().split(/\s+/).filter(Boolean);
    if (!t.length) return parts;
    return parts.filter((p) => {
      const m = materials.find((x) => x.id === p.materialId)?.name ?? "";
      const all = `${p.label} ${p.group} ${p.note} ${m}`.toLowerCase();
      return t.every((x) => all.includes(x));
    });
  }, [parts, q, materials]);
  const last = parts.at(-1);
  // The empty line at the end takes over what the part before it had in common.
  const blank: Part = useMemo(() => {
    const m = materials.find((x) => x.id === last?.materialId) ?? materials[0];
    return {
      id: draft,
      label: "",
      group: last?.group ?? "",
      qty: 1,
      length: 0,
      width: 0,
      materialId: m?.id ?? "",
      grain: m && m.grain !== "none" ? "length" : "any",
      edges: NONE,
      note: "",
    };
  }, [draft, last?.group, last?.materialId, materials]);
  const rows = q || locked ? shown : [...shown, blank];

  const v = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => 32,
    getItemKey: (i) => rows[i]?.id ?? i,
    overscan: 12,
  });

  const now = useRef(rows);
  now.current = rows;
  const change = (p: Part, c: Partial<Part>, key = "") => {
    if (p.id !== draft) return editPart(p.id, c, key);
    // Leaving the empty line as it is does not make a part.
    if (Object.entries(c).every(([k, val]) => p[k as keyof Part] === val)) return;
    edit((j) => ({ ...j, parts: [...j.parts, { ...blank, ...c }] }), key && `${p.id}.${key}`);
    setDraft(newId());
  };

  const focus = (row: number, col: string) => {
    if (row < 0 || row >= now.current.length) return false;
    const find = () =>
      scroller.current?.querySelector<HTMLElement>(`[data-row="${row}"] [data-cell="${col}"]`);
    const el = find();
    if (el) el.focus();
    else {
      v.scrollToIndex(row);
      setTimeout(() => find()?.focus(), 40);
    }
    return true;
  };
  const keys = (row: number, col: string) => (e: KeyboardEvent<HTMLElement>) => {
    const field = e.currentTarget instanceof HTMLInputElement ? e.currentTarget : null;
    const go = (r: number, c: string) => {
      if (focus(r, c)) e.preventDefault();
    };
    if (mod(e) && (e.key === "Delete" || (OS === "macos" && e.key === "Backspace"))) {
      const p = rows[row];
      if (p && p.id !== draft) {
        remove(new Set([p.id]));
        setTimeout(() => focus(Math.min(row, now.current.length - 1), col), 30);
      }
      e.preventDefault();
    } else if (mod(e) && e.key.toLowerCase() === "d") {
      const above = rows[row - 1];
      const p = rows[row];
      const f = ({ material: "materialId", tape: "edges" }[col] ?? col) as keyof Part;
      if (above && p) change(p, { [f]: above[f] });
      e.preventDefault();
    } else if (mod(e) || e.altKey) return;
    else if (e.key === "Enter" && field) {
      // Enter ends a line as in a spreadsheet: down, and back to the name after the last one.
      if (e.shiftKey) go(row - 1, col);
      else if (row === rows.length - 1) setTimeout(() => focus(row + 1, "label"), 30);
      else go(row + 1, col);
    } else if (e.key === "ArrowDown" && field) go(row + 1, col);
    else if (e.key === "ArrowUp" && field) go(row - 1, col);
    else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      const right = e.key === "ArrowRight";
      const at = field?.selectionStart ?? 0;
      const whole = field && field.selectionStart === 0 && field.selectionEnd === field.value.length;
      if (field && !whole && (right ? at < field.value.length : at > 0)) return;
      const next = COLS[COLS.indexOf(col) + (right ? 1 : -1)];
      if (next) go(row, next);
    }
  };
  const remove = (ids: ReadonlySet<string>) => {
    edit((j) => ({ ...j, parts: j.parts.filter((p) => !ids.has(p.id)) }));
    setPicked(new Set());
    say(
      `${count(ids.size, "line")} deleted. ${keyText("Ctrl+Z")} brings ${ids.size === 1 ? "it" : "them"} back.`,
    );
  };
  const all = (c: Partial<Part>) =>
    edit((j) => ({ ...j, parts: j.parts.map((p) => (picked.has(p.id) ? { ...p, ...c } : p)) }));
  const copyRows = (ids: ReadonlySet<string>) =>
    edit((j) => ({
      ...j,
      parts: j.parts.flatMap((p) => (ids.has(p.id) ? [p, { ...p, id: newId() }] : [p])),
    }));
  const pick = (id: string, e: Held) => {
    const next = new Set(mod(e) || e.shiftKey ? picked : []);
    if (e.shiftKey && anchor.current) {
      const a = shown.findIndex((p) => p.id === anchor.current);
      const b = shown.findIndex((p) => p.id === id);
      if (a >= 0) for (const p of shown.slice(Math.min(a, b), Math.max(a, b) + 1)) next.add(p.id);
    } else if (picked.has(id) && (mod(e) || picked.size === 1)) next.delete(id);
    else next.add(id);
    anchor.current = id;
    setPicked(next);
  };
  const importFile = () =>
    void act(api.chooseTable, (t) => t && useApp.setState({ dialog: { kind: "import", table: t } }));

  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the list is opened
  useEffect(() => {
    if (!parts.length && !locked) focus(0, "label");
  }, []);

  // Lines are drawn again only when they change, so they must reach the newest handlers.
  const latest = useRef({ change, keys, pick });
  latest.current = { change, keys, pick };
  const calls = useMemo<Calls>(
    () => ({
      change: (...a) => latest.current.change(...a),
      keys: (row, col) => (e) => latest.current.keys(row, col)(e),
      pick: (...a) => latest.current.pick(...a),
    }),
    [],
  );

  if (!open) return null;
  return (
    <div className="flex h-full">
      <section
        className="@container flex min-w-0 grow flex-col"
        aria-label="Parts"
        onPaste={(e) => {
          const text = e.clipboardData.getData("text/plain").replace(/\s+$/, "");
          if (locked || !/[\t\n]/.test(text)) return;
          e.preventDefault();
          void act(
            () => api.readTable(text),
            (table) => useApp.setState({ dialog: { kind: "import", table } }),
          );
        }}
      >
        <div className="flex h-[40px] shrink-0 items-center gap-2 px-3">
          {picked.size > 0 ? (
            <>
              <span className="mr-1 font-semibold">{count(picked.size, "line")} selected</span>
              <Drop
                trigger={<Button>Material</Button>}
                acts={materials.map((m) => ({
                  label: m.name,
                  run: () =>
                    all({ materialId: m.id, ...(m.grain === "none" ? { grain: "any" as const } : {}) }),
                }))}
              />
              <Drop
                trigger={<Button>Grain</Button>}
                acts={ORDER.map((g) => ({ label: GRAINS[g], run: () => all({ grain: g }) }))}
              />
              <TapePop
                className="btn"
                label="Edge tape for the selected lines"
                edges={shown.find((p) => picked.has(p.id))?.edges ?? NONE}
                tapes={tapes}
                onEdges={(edges) => all({ edges })}
              />
              <Button icon={CopyPlus} hint="Duplicate the selected lines" onClick={() => copyRows(picked)} />
              <Button
                icon={Trash2}
                hint="Delete the selected lines"
                className="btn-red"
                onClick={() => remove(picked)}
              />
              <Button look="quiet" icon={X} hint="Clear the selection" onClick={() => setPicked(new Set())} />
            </>
          ) : (
            <>
              <Button
                icon={LayoutTemplate}
                disabled={locked}
                onClick={() => useApp.setState({ dialog: { kind: "template" } })}
              >
                Add a cabinet
              </Button>
              <Button
                icon={FileInput}
                disabled={locked}
                hint="From a CSV file"
                keys="Ctrl+I"
                onClick={importFile}
              >
                Import
              </Button>
              {locked ? (
                <span className="text-done">This job is cut. Reopen it to change the parts.</span>
              ) : materials.length === 0 ? (
                <button type="button" className="text-chalk underline" onClick={() => void openRoom("room")}>
                  Add a material first
                </button>
              ) : (
                <span className="hidden text-pencil text-sm @[720px]:inline">
                  or paste rows from a spreadsheet
                </span>
              )}
            </>
          )}
          <span className="ml-auto" />
          <div className="relative w-[170px]">
            <Search size={14} className="absolute top-[7px] left-2 text-pencil" aria-hidden />
            <input
              data-find
              className="field !pl-7"
              placeholder="Find a part"
              aria-label="Find a part"
              value={q}
              onChange={(e) => setQ(e.target.value)}
              onKeyDown={(e) => e.key === "Escape" && setQ("")}
            />
          </div>
        </div>
        <div className="parts-grid shrink-0 overflow-hidden border-rule border-y bg-film [scrollbar-gutter:stable]">
          {["", "Part", "Qty", "Length", "Width", "Material", "Grain", "Tape", "Cabinet", "Note"].map(
            (h, i) => (
              <div
                key={h || i}
                className={`th ${i === 9 ? "parts-note !leading-[28px]" : ""} ${i >= 2 && i <= 4 ? "justify-end" : ""} ${
                  i === 6 || i === 7 ? "justify-center !px-0" : ""
                }`}
              >
                {i === 0 ? (
                  <input
                    type="checkbox"
                    aria-label="Select all lines"
                    className="mx-auto size-[13px]"
                    checked={shown.length > 0 && picked.size === shown.length}
                    onChange={(e) => setPicked(new Set(e.target.checked ? shown.map((p) => p.id) : []))}
                  />
                ) : (
                  h
                )}
              </div>
            ),
          )}
        </div>
        <div ref={scroller} className="min-h-0 grow overflow-y-scroll bg-sheet">
          <div style={{ height: v.getTotalSize() }} className="relative">
            {v.getVirtualItems().map((i) => {
              const p = rows[i.index];
              if (!p) return null;
              const isBlank = p.id === draft;
              return (
                <RightClick
                  key={i.key}
                  acts={
                    isBlank || locked
                      ? [
                          {
                            label: "Add a cabinet",
                            run: () => useApp.setState({ dialog: { kind: "template" } }),
                          },
                        ]
                      : [
                          { label: "Duplicate line", icon: CopyPlus, run: () => copyRows(new Set([p.id])) },
                          {
                            label: "Delete line",
                            icon: Trash2,
                            keys: "Ctrl+Del",
                            run: () => remove(new Set([p.id])),
                          },
                        ]
                  }
                >
                  <div
                    data-row={i.index}
                    style={{ transform: `translateY(${i.start}px)` }}
                    className={`parts-grid absolute inset-x-0 h-[32px] border-rule border-b ${
                      picked.has(p.id) ? "bg-chalk-wash" : ""
                    }`}
                  >
                    <Line
                      p={p}
                      n={i.index}
                      blank={isBlank}
                      picked={picked.has(p.id)}
                      unit={unit}
                      materials={materials}
                      tapes={tapes}
                      locked={locked}
                      {...calls}
                    />
                  </div>
                </RightClick>
              );
            })}
          </div>
          {q && shown.length === 0 && <p className="px-4 py-3 text-pencil">No part matches “{q}”.</p>}
          {!q && parts.length === 0 && (
            <div className="max-w-[60ch] px-4 py-5 text-pencil">
              <p>
                Type a name, press <b className="font-semibold text-graphite">Tab</b> through the sizes and{" "}
                <b className="font-semibold text-graphite">Enter</b> for the next part. Sizes can be written
                as <span className="num text-graphite">{unit === "mm" ? "720" : "23 3/4"}</span>,{" "}
                <span className="num text-graphite">{unit === "mm" ? "60 cm" : "2' 6\""}</span> or{" "}
                <span className="num text-graphite">{unit === "mm" ? '23 1/2"' : "600 mm"}</span>.
              </p>
            </div>
          )}
        </div>
      </section>
      <PlanStrip />
    </div>
  );
}

type Calls = {
  change: (p: Part, c: Partial<Part>, key?: string) => void;
  keys: (row: number, col: string) => (e: KeyboardEvent<HTMLElement>) => void;
  pick: (id: string, e: Held) => void;
};
type LineProps = Calls & {
  p: Part;
  n: number;
  blank: boolean;
  picked: boolean;
  unit: Unit;
  materials: Material[];
  tapes: Tape[];
  locked: boolean;
};

const Line = memo(
  function Line({ p, n, blank, picked, unit, materials, tapes, locked, change, keys, pick }: LineProps) {
    const m = materials.find((x) => x.id === p.materialId);
    const bar = m?.kind === "length";
    const name = p.label || (blank ? "new part" : `line ${n + 1}`);
    const problem = (why: string | null) => (why ? warn(why) : settle());
    const options = useMemo(() => materials.map((x) => ({ value: x.id, label: x.name })), [materials]);
    const noGrain = !m || m.grain === "none" || bar;
    return (
      <>
        <button
          type="button"
          tabIndex={-1}
          disabled={blank}
          aria-label={blank ? undefined : `${n + 1}, select ${name}`}
          aria-pressed={picked}
          className={`text-center text-sm ${picked ? "font-semibold text-chalk" : "text-pencil"} ${blank ? "" : "hover:bg-film-deep"}`}
          onClick={(e) => pick(p.id, e)}
        >
          {blank ? "+" : n + 1}
        </button>
        <input
          data-cell="label"
          className="cell"
          aria-label={`Name of ${name}`}
          placeholder={blank ? "Add a part" : "Unnamed"}
          maxLength={200}
          value={p.label}
          title={p.label}
          disabled={locked}
          autoComplete="off"
          onChange={(e) => change(p, { label: e.target.value }, "label")}
          onKeyDown={keys(n, "label")}
        />
        <CountInput
          data-cell="qty"
          className={`cell num text-right ${blank ? "text-pencil" : ""}`}
          aria-label={`Quantity of ${name}`}
          min={0}
          max={9999}
          value={p.qty}
          disabled={locked}
          onValue={(qty) => change(p, { qty })}
          onProblem={problem}
          onKeyDown={keys(n, "qty")}
        />
        <SizeInput
          data-cell="length"
          className="cell num text-right"
          aria-label={`Length of ${name}`}
          placeholder={blank ? "" : "?"}
          value={p.length}
          unit={unit}
          disabled={locked}
          onValue={(length) => change(p, { length })}
          onProblem={problem}
          onKeyDown={keys(n, "length")}
        />
        <SizeInput
          data-cell="width"
          className="cell num text-right"
          aria-label={`Width of ${name}`}
          placeholder={blank || bar ? "" : "?"}
          title={bar ? "Sold by length, so the width is not cut" : undefined}
          value={bar ? 0 : p.width}
          unit={unit}
          disabled={locked || bar}
          onValue={(width) => change(p, { width })}
          onProblem={problem}
          onKeyDown={keys(n, "width")}
        />
        <Pick
          data-cell="material"
          className={`cell ${blank ? "text-pencil" : ""}`}
          label={`Material of ${name}`}
          value={p.materialId}
          options={options}
          disabled={locked}
          onValue={(materialId) => {
            const x = materials.find((y) => y.id === materialId);
            const was = noGrain && x && x.grain !== "none" ? { grain: "length" as const } : {};
            change(p, { materialId, ...was });
          }}
          onKeyDown={keys(n, "material")}
        />
        <button
          type="button"
          data-cell="grain"
          disabled={locked || noGrain}
          aria-label={`${name}: ${noGrain ? "no grain to follow" : GRAINS[p.grain]}`}
          title={noGrain ? "This material has no grain to follow" : `${GRAINS[p.grain]}. Click to change.`}
          className={`cell flex items-center justify-center !px-0 ${p.grain === "any" ? "text-pencil" : ""}`}
          onClick={() => {
            const g = ORDER[(ORDER.indexOf(p.grain) + 1) % 3];
            if (g) change(p, { grain: g });
          }}
          onKeyDown={keys(n, "grain")}
        >
          {noGrain ? <span className="text-pencil opacity-50">–</span> : <GrainMark grain={p.grain} />}
        </button>
        {bar ? (
          <span className="flex items-center justify-center text-pencil opacity-50">–</span>
        ) : (
          <TapePop
            cell="tape"
            className="cell flex items-center justify-center !px-0"
            label={`Edge tape of ${name}`}
            edges={p.edges}
            tapes={tapes}
            disabled={locked}
            onEdges={(edges) => change(p, { edges })}
            onKeyDown={keys(n, "tape")}
          />
        )}
        <input
          data-cell="group"
          className={`cell ${blank ? "text-pencil" : ""}`}
          aria-label={`Cabinet of ${name}`}
          maxLength={200}
          value={p.group}
          title={p.group}
          disabled={locked}
          autoComplete="off"
          onChange={(e) => change(p, { group: e.target.value }, "group")}
          onKeyDown={keys(n, "group")}
        />
        <input
          data-cell="note"
          className="cell parts-note"
          aria-label={`Note on ${name}`}
          maxLength={500}
          value={p.note}
          title={p.note}
          disabled={locked}
          autoComplete="off"
          onChange={(e) => change(p, { note: e.target.value }, "note")}
          onKeyDown={keys(n, "note")}
        />
      </>
    );
  },
  (a, b) =>
    !a.blank &&
    !b.blank &&
    a.p === b.p &&
    a.n === b.n &&
    a.picked === b.picked &&
    a.materials === b.materials &&
    a.tapes === b.tapes &&
    a.locked === b.locked,
);
