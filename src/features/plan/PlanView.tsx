// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  ChevronDown,
  Hammer,
  Maximize,
  Minus,
  Pause,
  Play,
  Plus,
  SkipBack,
  SkipForward,
  Square,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Board } from "@/components/Board";
import { Blank, Button, Check, Field, Seg } from "@/components/ui/basics";
import { type Option, Pick } from "@/components/ui/inputs";
import { Pop } from "@/components/ui/overlay";
import { Lost } from "@/features/parts/PlanStrip";
import { doneOn, frees, unitName, word } from "@/lib/cuts";
import { allSheets, count, money, origin, percent, shares, stockOf } from "@/lib/format";
import {
  api,
  type FirstCut,
  type MaterialPlan,
  type Objective,
  type Opened,
  type Plan,
  type Sheet,
} from "@/lib/ipc";
import { mod } from "@/lib/os";
import { usePlay } from "@/lib/play";
import { edit, flush, pieces, plan as search, ticked, useApp, view } from "@/lib/store";
import { pair, show } from "@/lib/units";

export const OBJECTIVES: (Option & { value: Objective })[] = [
  { value: "waste", label: "Least waste", note: "Leaves the largest offcuts worth keeping" },
  { value: "sheets", label: "Fewest sheets", note: "Uses as few sheets as it can, whatever they cost" },
  { value: "cost", label: "Lowest cost", note: "Uses the prices in the stock room" },
  { value: "easy", label: "Easiest to cut", note: "Straight strips, and few changes of the fence" },
];
const FIRST: [FirstCut, string][] = [
  ["either", "Either way"],
  ["along", "Rip"],
  ["across", "Crosscut"],
];

export function PlanView() {
  const open = useApp((s) => s.open);
  const planning = useApp((s) => s.planning !== null);
  if (!open) return null;
  const { plan } = open;
  if (!plan || allSheets(plan).length + plan.materials.length === 0) {
    const n = pieces(open.job);
    return planning ? (
      <Searching />
    ) : (
      <Blank
        title={n ? "No plan yet" : "Nothing to cut yet"}
        action={
          n ? (
            <Button look="main" onClick={() => void search(6)}>
              Plan cuts
            </Button>
          ) : (
            <Button look="main" onClick={() => useApp.setState({ tab: "parts" })}>
              Add parts
            </Button>
          )
        }
      >
        {n
          ? "Kerfline tries thousands of layouts and keeps the best one that a table saw or panel saw can really cut."
          : "Add the parts of this job first. The plan appears as soon as one of them has a size and a material."}
      </Blank>
    );
  }
  return <Planned open={open} plan={plan} />;
}

function Searching() {
  const p = useApp((s) => s.planning);
  return (
    <div className="flex h-full flex-col items-start px-[10%] pt-[11vh]">
      <h2 className="font-bold text-xl">Trying layouts</h2>
      <p className="mt-2 text-pencil">{p?.material ? `Working on ${p.material}` : "Starting"}</p>
      <div className="mt-4 h-[4px] w-[320px] bg-rule">
        <div className="h-full bg-chalk" style={{ width: `${Math.round((p?.share ?? 0) * 100)}%` }} />
      </div>
      <Button className="mt-5" icon={Square} onClick={() => void api.stopPlanning(false)}>
        Stop and use the best so far
      </Button>
    </div>
  );
}

function Planned({ open, plan }: { open: Opened; plan: Plan }) {
  const pick = useApp((s) => s.pick);
  const currency = useApp((s) => s.boot?.setup.currency ?? "EUR");
  const planning = useApp((s) => s.planning !== null);
  const long = useApp((s) => s.planning?.long ?? false);
  const locked = open.cutAt !== null;
  const started = ticked(open);
  const mi = plan.materials[pick.material] ? pick.material : 0;
  const m = plan.materials[mi];
  const sheet = m?.sheets[pick.sheet] ?? m?.sheets[0];
  const total = shares(allSheets(plan));
  const cost = allSheets(plan).reduce((n, s) => n + s.cost, 0);
  const o = open.job.options;
  const option = (c: Partial<typeof o>) => edit((j) => ({ ...j, options: { ...j.options, ...c } }));
  const useful = plan.materials.filter((x) => x.sheets.length);
  // Metres of timber and square metres of board do not add up, so the shares speak of the board.
  const mixed = new Set(useful.map((x) => x.material.kind)).size > 1;
  return (
    <div className="flex h-full flex-col">
      <div className="flex min-h-[44px] shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-rule border-b bg-sheet px-3 py-1.5">
        <div className="flex items-center gap-2">
          <Pick
            className="btn w-[142px] !justify-start"
            label="Plan for"
            value={o.objective}
            options={OBJECTIVES}
            disabled={locked}
            onValue={(v) => option({ objective: v as Objective })}
          />
          <Pop
            label="How to cut"
            width={320}
            trigger={
              <Button disabled={locked}>
                Options
                <ChevronDown size={13} aria-hidden />
              </Button>
            }
          >
            <Field label="First cut across a whole sheet">
              <span />
            </Field>
            <Seg
              label="First cut"
              value={o.firstCut}
              options={FIRST}
              onChange={(firstCut) => option({ firstCut })}
            />
            <div className="mt-2">
              <Check
                checked={o.useOffcuts}
                onChange={(useOffcuts) => option({ useOffcuts })}
                note="Before opening a new sheet, where they suit"
              >
                Use offcuts from the rack
              </Check>
              <Check
                checked={o.deductTape}
                onChange={(deductTape) => option({ deductTape })}
                note="So that parts reach their size once they are taped"
              >
                Cut parts smaller by the edge tape
              </Check>
            </div>
          </Pop>
        </div>
        {sheet && (
          <dl className="flex min-w-0 flex-wrap gap-x-4 gap-y-1">
            <Stat
              name={useful.every((x) => x.material.kind === "sheet") ? "Sheets" : "Pieces of stock"}
              value={String(stockOf(allSheets(plan)).length)}
              note={useful.length > 0 && useful.every((x) => x.proven) ? "fewest possible" : undefined}
            />
            <Stat name={mixed ? "Sheets used" : "Used"} value={percent(total.used)} />
            <Stat name="Kept" value={percent(total.kept)} />
            <Stat name="Waste" value={percent(total.lost)} />
            {cost > 0 && <Stat name="Stock" value={money(cost, currency)} />}
          </dl>
        )}
        <span className="ml-auto" />
        <div className="flex items-center gap-2">
          {long ? (
            <Button icon={Square} onClick={() => void api.stopPlanning(false)}>
              Stop, keep the best
            </Button>
          ) : (
            !locked &&
            !started &&
            sheet && (
              <>
                <Button
                  hint="Plans the job for each aim and shows sheets, cost, waste and work side by side"
                  onClick={() => useApp.setState({ dialog: { kind: "compare" } })}
                >
                  Compare
                </Button>
                <Button
                  hint="Searches for half a minute and keeps the plan only if it is better"
                  onClick={() => void search(30)}
                >
                  Look harder
                </Button>
              </>
            )
          )}
          <Button
            icon={Hammer}
            hint="Large type for the saw, one cut at a time"
            keys="F9"
            disabled={!sheet}
            onClick={() => void flush().then(() => useApp.setState({ workshop: true }))}
          >
            Workshop
          </Button>
        </div>
      </div>
      {!open.fits && !planning && (
        <div
          role="status"
          className="flex shrink-0 items-center gap-3 border-rule border-b bg-chalk-wash px-3 py-1.5"
        >
          <span className="grow">
            {started
              ? "The parts or the stock have changed, and cutting has begun. The rest can be planned from the pieces on the bench and new stock."
              : "The parts or the stock have changed since this plan was made."}
          </span>
          {started && (
            <Button
              look="quiet"
              onClick={() =>
                useApp.setState({
                  dialog: {
                    kind: "ask",
                    title: "Start the plan over?",
                    text: "Everything ticked off is forgotten, and the job is planned as if nothing had been cut.",
                    yes: "Start over",
                    danger: true,
                    run: () => void search(6, true, true),
                  },
                })
              }
            >
              Start over
            </Button>
          )}
          <Button look="main" onClick={() => void search(6)}>
            {started ? "Plan the rest" : "Plan again"}
          </Button>
        </div>
      )}
      <div className="flex min-h-0 grow">
        <Rack open={open} plan={plan} mi={mi} si={m?.sheets[pick.sheet] ? pick.sheet : 0} />
        {m && sheet ? (
          <Stage
            key={`${mi}/${m.sheets.indexOf(sheet)}`}
            open={open}
            plan={plan}
            m={m}
            mi={mi}
            sheet={sheet}
          />
        ) : (
          <div className="grow p-6">{m && <Lost m={m} all />}</div>
        )}
      </div>
    </div>
  );
}

const Stat = ({ name, value, note }: { name: string; value: string; note?: string }) => (
  <div className="flex max-w-[260px] items-baseline gap-1.5">
    <dt className="min-w-0 truncate text-pencil text-sm" title={name}>
      {name}
    </dt>
    <dd className="shrink-0 font-semibold">
      {value}
      {note && <span className="font-normal text-done text-sm"> ({note})</span>}
    </dd>
  </div>
);

/** All sheets, by material. Arrow keys move through them. */
function Rack({ open, plan, mi, si }: { open: Opened; plan: Plan; mi: number; si: number }) {
  const list = useRef<HTMLElement>(null);
  const all = plan.materials.flatMap((m, a) => m.sheets.map((_, b) => [a, b] as const));
  const at = all.findIndex(([a, b]) => a === mi && b === si);
  const to = (i: number) => {
    const next = all[i];
    if (!next) return;
    useApp.setState({ pick: { material: next[0], sheet: next[1] } });
    requestAnimationFrame(() => {
      const el = list.current?.querySelector<HTMLElement>('[aria-current="true"]');
      el?.focus({ preventScroll: true });
      el?.scrollIntoView({ block: "nearest" });
    });
  };
  return (
    <nav
      ref={list}
      aria-label="Sheets"
      className="w-[clamp(140px,14vw,200px)] shrink-0 overflow-y-auto border-rule border-r bg-film px-2 py-2"
      onKeyDown={(e) => {
        if (e.key === "ArrowDown") to(at + 1);
        else if (e.key === "ArrowUp") to(at - 1);
        else return;
        e.preventDefault();
      }}
    >
      {plan.materials.map((m, a) => (
        <section key={m.material.id || a} className="mb-3">
          <h2 className="truncate font-semibold text-sm" title={m.material.name}>
            {m.material.name || "No material"}
          </h2>
          {m.sheets.length > 0 && (
            <p className="mb-1 text-pencil text-sm">
              {stockOf(m.sheets).length} {unitName(m, stockOf(m.sheets).length)},{" "}
              {percent(shares(m.sheets).used)} used
              {m.proven && <span className="block text-done">Fewest possible</span>}
            </p>
          )}
          <Lost m={m} />
          {m.sheets.map((s, b) => {
            const on = a === mi && b === si;
            const done = doneOn(open, m, b);
            return (
              <button
                // biome-ignore lint/suspicious/noArrayIndexKey: a sheet is known by its number
                key={b}
                type="button"
                aria-current={on}
                className={`mb-1 block w-full p-1.5 text-left text-sm ${on ? "bg-chalk-wash outline-2 outline-chalk -outline-offset-2" : "hover:bg-film-deep"}`}
                onClick={() => useApp.setState({ pick: { material: a, sheet: b } })}
              >
                <Board
                  plan={plan}
                  m={m}
                  sheet={s}
                  seed={a * 3 + b}
                  unit={open.job.unit}
                  step={null}
                  small
                  label=""
                  className={m.material.kind === "sheet" ? "aspect-[2/1] w-full" : "h-[14px] w-full"}
                />
                <span className="mt-1 flex justify-between gap-1">
                  <span className="truncate">{origin(s) ? `${b + 1}, ${origin(s)}` : b + 1}</span>
                  <span className={done ? "text-done" : "text-pencil"}>
                    {done >= s.cuts.length && done > 0
                      ? "Cut"
                      : done
                        ? `${done} of ${s.cuts.length}`
                        : percent(shares([s]).used)}
                  </span>
                </span>
              </button>
            );
          })}
        </section>
      ))}
    </nav>
  );
}

function Stage({
  open,
  plan,
  m,
  mi,
  sheet,
}: {
  open: Opened;
  plan: Plan;
  m: MaterialPlan;
  mi: number;
  sheet: Sheet;
}) {
  const unit = open.job.unit;
  const bar = m.material.kind === "length";
  const n = m.sheets.indexOf(sheet);
  const cuts = sheet.cuts;
  const { step, playing, play, pause, go } = usePlay(cuts);
  const [over, setOver] = useState<number | null>(null);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [wide, setWide] = useState(view.get("cuts") !== "closed");
  const stage = useRef<HTMLDivElement>(null);
  const share = shares([sheet]);
  const at = step === null ? null : Math.min(Math.floor(step), cuts.length);
  const now = at === null ? undefined : cuts[at];

  const scale = useCallback((to: number, x = 0, y = 0) => {
    setZoom((z) => {
      const next = Math.min(12, Math.max(1, to));
      setPan((p) =>
        next === 1 ? { x: 0, y: 0 } : { x: x - ((x - p.x) * next) / z, y: y - ((y - p.y) * next) / z },
      );
      return next;
    });
  }, []);
  // React listens to the wheel passively, which would scroll as well as zoom.
  const zoomed = useRef(1);
  zoomed.current = zoom;
  useEffect(() => {
    const el = stage.current;
    if (!el || bar) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      scale(
        zoomed.current * (e.deltaY < 0 ? 1.2 : 1 / 1.2),
        e.clientX - r.left - r.width / 2,
        e.clientY - r.top - r.height / 2,
      );
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [scale, bar]);

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const s = useApp.getState();
      if (s.dialog || s.palette || mod(e) || e.altKey) return;
      const t = e.target as HTMLElement;
      if (t.matches("input:not([type=range]),textarea,[role=combobox],[role=radio],[role=tab]")) return;
      if (e.key === " " && !t.matches("button,[role=button]")) playing ? pause() : play();
      else if (e.key === "ArrowRight" && !t.matches("[type=range]"))
        go(Math.min(cuts.length, (at ?? -1) + 1));
      else if (e.key === "ArrowLeft" && !t.matches("[type=range]"))
        go(at === null || at === 0 ? null : at - 1);
      else if (e.key === "Escape" && step !== null) go(null);
      else return;
      e.preventDefault();
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  });

  const p = over === null ? null : sheet.placed[over];
  const part = p && plan.parts.find((x) => x.id === p.partId);
  const caption = part
    ? `${part.label || "Part"}${part.qty > 1 ? `, ${p.copy} of ${part.qty}` : ""}: ${pair(p.rect.l, p.rect.w, unit)}${p.turned ? ", turned" : ""}${part.group ? `, for ${part.group}` : ""}${part.note ? `. ${part.note}` : ""}`
    : "";
  const label = `${bar ? "Length" : "Sheet"} ${n + 1} of ${m.sheets.length}, ${m.material.name}, ${count(sheet.placed.length, "part")}, ${count(cuts.length, "cut")}`;
  return (
    <>
      <div className="flex min-w-0 grow flex-col">
        <div className="flex h-[36px] shrink-0 items-center gap-3 px-4">
          <h2 className="shrink-0 font-semibold">
            {bar ? "Length" : "Sheet"} {n + 1} of {m.sheets.length}
          </h2>
          <span className="num shrink-0">{pair(sheet.length, sheet.width, unit)}</span>
          {origin(sheet) && <span className="shrink-0">{origin(sheet)}</span>}
          <span className="min-w-0 truncate text-pencil" title={caption || undefined}>
            {caption || `${m.material.name}, ${sheet.closed ? "closed" : `${percent(share.used)} used`}`}
          </span>
          {!bar && (
            <span className="ml-auto flex shrink-0">
              <Button
                look="quiet"
                icon={Minus}
                hint="Zoom out"
                disabled={zoom <= 1}
                onClick={() => scale(zoom / 1.4)}
              />
              <Button
                look="quiet"
                icon={Maximize}
                hint="Whole sheet"
                disabled={zoom === 1}
                onClick={() => scale(1)}
              />
              <Button look="quiet" icon={Plus} hint="Zoom in" onClick={() => scale(zoom * 1.4)} />
            </span>
          )}
        </div>
        {/* biome-ignore lint/a11y/noStaticElementInteractions: dragging only moves the view; the zoom buttons do the same */}
        <div
          ref={stage}
          className={`min-h-0 grow ${zoom > 1 ? "cursor-grab active:cursor-grabbing" : ""} ${bar ? "flex flex-col justify-center" : ""}`}
          onPointerDown={(e) => {
            if (zoom <= 1) return;
            const from = { x: e.clientX - pan.x, y: e.clientY - pan.y };
            const el = e.currentTarget;
            el.setPointerCapture(e.pointerId);
            const move = (x: PointerEvent) => setPan({ x: x.clientX - from.x, y: x.clientY - from.y });
            el.addEventListener("pointermove", move);
            el.addEventListener("pointerup", () => el.removeEventListener("pointermove", move), {
              once: true,
            });
          }}
          onDoubleClick={() => scale(1)}
        >
          <Board
            plan={plan}
            m={m}
            sheet={sheet}
            seed={mi * 3 + n}
            unit={unit}
            step={step}
            chalk
            over={over}
            onOver={setOver}
            pad={bar ? 16 : 18}
            zoom={zoom}
            pan={pan}
            label={label}
            className={bar ? "h-[150px] w-full" : "size-full"}
          />
        </div>
        <div className="flex h-[44px] shrink-0 items-center gap-1 border-rule border-t bg-sheet px-3">
          <Button
            look="quiet"
            icon={SkipBack}
            hint="One cut back"
            keys="←"
            disabled={at === null}
            onClick={() => go(at ? at - 1 : null)}
          />
          <Button
            icon={playing ? Pause : Play}
            hint={playing ? "Pause" : "Play the cuts in order"}
            keys="Space"
            disabled={!cuts.length}
            onClick={playing ? pause : play}
          />
          <Button
            look="quiet"
            icon={SkipForward}
            hint="One cut on"
            keys="→"
            disabled={at === cuts.length}
            onClick={() => go(Math.min(cuts.length, (at ?? -1) + 1))}
          />
          <input
            type="range"
            className="saw mx-2 min-w-[80px] grow"
            aria-label="Cuts made"
            min={0}
            max={cuts.length}
            step={1}
            value={at ?? 0}
            style={{ "--at": `${(100 * (step ?? 0)) / Math.max(1, cuts.length)}%` } as React.CSSProperties}
            onChange={(e) => go(Number(e.target.value))}
          />
          <span className="w-[clamp(120px,24%,300px)] truncate text-right" aria-live="off">
            {at === null ? (
              <span className="text-pencil">{count(cuts.length, "cut")}</span>
            ) : now ? (
              <>
                Cut {at + 1}: {word(now, bar)} <b className="num font-semibold">{show(now.fence, unit)}</b>
              </>
            ) : (
              <span className="text-done">All {cuts.length} cuts made</span>
            )}
          </span>
          {at !== null && (
            <Button look="quiet" onClick={() => go(null)}>
              Whole plan
            </Button>
          )}
          <Button
            look="quiet"
            aria-pressed={wide}
            onClick={() => {
              view.set("cuts", wide ? "closed" : "open");
              setWide(!wide);
            }}
          >
            Cut list
          </Button>
        </div>
      </div>
      {wide && <CutList plan={plan} m={m} sheet={sheet} at={at} unit={unit} go={go} />}
    </>
  );
}

function CutList({
  plan,
  m,
  sheet,
  at,
  unit,
  go,
}: {
  plan: Plan;
  m: MaterialPlan;
  sheet: Sheet;
  at: number | null;
  unit: Opened["job"]["unit"];
  go: (n: number) => void;
}) {
  const bar = m.material.kind === "length";
  const list = useRef<HTMLOListElement>(null);
  const names = useMemo(() => sheet.cuts.map((c) => frees(plan, sheet, c).join(" and ")), [plan, sheet]);
  useEffect(() => {
    if (at !== null) list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  }, [at]);
  return (
    <aside
      aria-label="Cut list"
      className="flex w-[clamp(256px,23vw,320px)] shrink-0 flex-col border-rule border-l bg-sheet"
    >
      <h2 className="flex h-[36px] shrink-0 items-center justify-between border-rule border-b px-3 font-semibold">
        Cuts in order
        <span className="font-normal text-pencil text-sm">
          saw cut <span className="num">{show(m.material.kerf, unit)}</span>
        </span>
      </h2>
      {sheet.cuts.length === 0 && <p className="p-3 text-pencil">No cuts. The part is the whole piece.</p>}
      <ol ref={list} className="min-h-0 grow overflow-y-auto">
        {sheet.cuts.map((c, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: a cut is known by its number
          <li key={i}>
            <button
              type="button"
              aria-current={at === i ? "step" : undefined}
              className={`grid min-h-[30px] w-full grid-cols-[24px_60px_64px_1fr] items-center gap-1 border-rule border-b px-2 py-1 text-left ${
                at === i ? "bg-chalk-wash" : "hover:bg-film"
              } ${at !== null && i < at ? "text-pencil" : ""}`}
              onClick={() => go(i)}
            >
              <span className="text-right text-pencil">{i + 1}</span>
              <span className="pl-1">{word(c, bar)}</span>
              <span className="num text-right font-medium">{show(c.fence, unit)}</span>
              <span className="truncate pl-1 text-pencil text-sm" title={names[i]}>
                {names[i]}
              </span>
            </button>
          </li>
        ))}
      </ol>
    </aside>
  );
}
