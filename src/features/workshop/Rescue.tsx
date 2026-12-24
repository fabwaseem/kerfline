// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Channel } from "@tauri-apps/api/core";
import { ArrowLeft, ChevronLeft, ChevronRight } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button, Seg } from "@/components/ui/basics";
import { SizeInput } from "@/components/ui/inputs";
import { doneOn, frees, word } from "@/lib/cuts";
import { count, money } from "@/lib/format";
import { api, code, type Lying, message, type Rescue as Way } from "@/lib/ipc";
import { goBack, takeWay, useApp } from "@/lib/store";
import { pair, show } from "@/lib/units";
import { Bench } from "./Bench";

type Mark = { of: Lying; length: number; width: number };
const same = (a: Lying, b: Lying) =>
  a.material === b.material &&
  a.sheet === b.sheet &&
  a.rect.x === b.rect.x &&
  a.rect.y === b.rect.y &&
  a.rect.l === b.rect.l &&
  a.rect.w === b.rect.w;

/** A cut went wrong or a piece is spoiled: say what happened, and see how to go on from what is left. */
export function Rescue({
  start,
  rest,
  onDone,
}: {
  /** Material and sheet on the saw. */
  start: [number, number];
  /** Nothing went wrong: only plan what is left again. */
  rest: boolean;
  onDone: (next: [number, number] | null) => void;
}) {
  const open = useApp((s) => s.open);
  const currency = useApp((s) => s.boot?.setup.currency ?? "EUR");
  const plan = open?.plan;
  const id = open?.id ?? "";
  const begun = useMemo(
    () =>
      (plan?.materials ?? []).flatMap((m, a) =>
        m.sheets.flatMap((s, b) =>
          s.closed || s.moved.length || (open && doneOn(open, m, b) > 0) ? [[a, b] as [number, number]] : [],
        ),
      ),
    [plan, open],
  );
  const [at, setAt] = useState(() => {
    const here = begun.findIndex(([a, b]) => a === start[0] && b === start[1]);
    return here < 0 ? Math.max(0, begun.length - 1) : here;
  });
  const [wrong, setWrong] = useState<{ sheet: [number, number]; fence: number } | null>(null);
  const [marks, setMarks] = useState<Mark[]>([]);
  const [bench, setBench] = useState<Lying[] | null>(null);
  const [picked, setPicked] = useState<Lying | null>(null);
  const [bad, setBad] = useState("");
  const [share, setShare] = useState<number | null>(null);
  const [ways, setWays] = useState<Way[] | null>(null);
  const [way, setWay] = useState(0);
  const [cut, setCut] = useState<"cut" | "piece">("piece");
  const alive = useRef(true);
  const busy = useRef(false);
  const title = useRef<HTMLHeadingElement>(null);

  const [mi, si] = begun[at] ?? start;
  const m = plan?.materials[mi];
  const sheet = m?.sheets[si];
  const done = open && m && sheet ? doneOn(open, m, si) : 0;
  const last = sheet && !sheet.closed && done > 0 ? sheet.cuts[done - 1] : undefined;
  const bar = m?.material.kind === "length";
  const told = useMemo(() => {
    const w = wrong && plan?.materials[wrong.sheet[0]];
    return w ? { material: w.material.id, sheet: wrong.sheet[1], fence: wrong.fence } : null;
  }, [wrong, plan]);

  useEffect(() => {
    let on = true;
    api.bench(id, told).then(
      (b) => {
        if (!on) return;
        setBench(b);
        setBad("");
      },
      (e) => {
        if (!on) return;
        setBad(message(e));
        setWrong(null);
      },
    );
    return () => {
      on = false;
    };
  }, [id, told]);

  const work = useCallback(async () => {
    busy.current = true;
    setShare(0);
    setBad("");
    const on = new Channel<{ share: number | null; material: string; sheets: number }>();
    on.onmessage = (t) => alive.current && setShare((s) => (s === null ? s : Math.max(s, t.share ?? 0)));
    try {
      const found = await api.replan(
        id,
        {
          wrong: told,
          marks: marks.map((k) => ({
            material: k.of.material,
            sheet: k.of.sheet,
            rect: k.of.rect,
            length: k.length,
            width: k.width,
          })),
        },
        on,
      );
      if (!alive.current) return;
      setWays(found);
      setWay(0);
      requestAnimationFrame(() => title.current?.focus());
    } catch (e) {
      if (alive.current && code(e) !== "stopped") setBad(message(e));
    } finally {
      busy.current = false;
      if (alive.current) setShare(null);
    }
  }, [id, told, marks]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: asked for once, on arrival
  useEffect(() => {
    alive.current = true;
    const t = rest ? setTimeout(() => void work()) : undefined;
    return () => {
      clearTimeout(t);
      alive.current = false;
      if (busy.current) void api.stopPlanning(true).catch(() => {});
    };
  }, []);

  const x = ways?.[way];
  /** Pieces of the new plan that get a number, with what is made of them. */
  const tagged = useMemo(() => {
    if (!x || !plan) return [];
    return x.plan.materials.flatMap((nm) => {
      const old = plan.materials.find((o) => o.material.id === nm.material.id);
      const known = new Set(old?.sheets.map((s) => s.stockId));
      return nm.sheets.flatMap((s) => {
        const parent = s.piece && nm.sheets[s.piece.sheet];
        const from = parent?.moved.find((q) => q.id === s.stockId);
        if (!s.piece || !from || known.has(s.stockId)) return [];
        const names = new Map<string, number>();
        for (const q of s.placed) {
          const label = x.plan.parts.find((p) => p.id === q.partId)?.label || "Part";
          names.set(label, (names.get(label) ?? 0) + 1);
        }
        return [
          {
            tag: s.piece.tag,
            material: nm.material,
            rect: from.rect,
            length: s.length,
            width: s.width,
            makes: [...names].map(([n, k]) => (k > 1 ? `${k} × ${n}` : n)).join(", "),
          },
        ];
      });
    });
  }, [x, plan]);

  if (!open || !plan || !m || !sheet) return null;
  const unit = open.job.unit;
  const mine = (bench ?? [])
    .filter((p) => p.material === m.material.id && p.sheet === si)
    .sort((p, q) => p.rect.y - q.rect.y || p.rect.x - q.rect.x);
  const mark = (p: Lying) => marks.find((k) => same(k.of, p));
  const put = (of: Lying, change: Partial<Mark> | null) => {
    setMarks((all) => {
      const old = all.find((k) => same(k.of, of)) ?? { of, length: 0, width: 0 };
      const others = all.filter((k) => !same(k.of, of));
      return change ? [...others, { ...old, ...change }] : others;
    });
  };
  const spoken = marks.length > 0 || wrong !== null;
  const kind = last ? word(last, bar ?? false) : "";
  const leave = () => (ways && !rest ? setWays(null) : onDone(null));
  const pickedMark = picked && mark(picked);
  const nothing = x && x.sheets === 0 && x.pieces === 0 && x.changed === 0 && x.missing === 0 && !spoken;
  return (
    <section
      aria-label="Go on from what is on the bench"
      className="flex min-h-0 grow flex-col"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || e.defaultPrevented) return;
        e.stopPropagation();
        e.preventDefault();
        leave();
      }}
    >
      <div className="flex h-[56px] shrink-0 items-center gap-3 border-rule border-b bg-sheet px-4">
        <Button icon={ArrowLeft} className="!h-[36px]" onClick={() => onDone(null)} hint="Change nothing">
          Back to the saw
        </Button>
        <Button
          icon={ChevronLeft}
          className="!size-[36px]"
          hint="Sheet before"
          disabled={at === 0}
          onClick={() => {
            setAt(at - 1);
            setPicked(null);
          }}
        />
        <div className="min-w-0 grow truncate text-[20px] leading-[24px]">
          <b className="font-bold">
            On the bench from {bar ? "length" : "sheet"} {si + 1}
          </b>
          <span className="ml-4 text-pencil">{m.material.name}</span>
        </div>
        <Button
          icon={ChevronRight}
          className="!size-[36px]"
          hint="Next sheet"
          disabled={at >= begun.length - 1}
          onClick={() => {
            setAt(at + 1);
            setPicked(null);
          }}
        />
      </div>
      <div className="flex min-h-0 grow">
        <div className="min-w-0 grow">
          <Bench
            plan={plan}
            m={m}
            sheet={sheet}
            seed={mi * 3 + si}
            unit={unit}
            pieces={mine}
            state={(p) => {
              const k = mark(p);
              if (!k) return undefined;
              const spoiled = !k.length || (!bar && !k.width);
              return { spoiled, good: bar ? show(k.length, unit) : pair(k.length, k.width, unit) };
            }}
            tag={(p) =>
              tagged.find(
                (t) =>
                  t.material.id === p.material &&
                  t.rect.x === p.rect.x &&
                  t.rect.y === p.rect.y &&
                  t.rect.l === p.rect.l &&
                  t.rect.w === p.rect.w &&
                  // The same place on another sheet is another piece.
                  x?.plan.materials
                    .find((q) => q.material.id === p.material)
                    ?.sheets[p.sheet]?.moved.some((q) => q.id === `bench-${t.tag}`),
              )?.tag
            }
            picked={(p) => picked !== null && same(p, picked)}
            onPick={
              ways || share !== null
                ? undefined
                : (p) => {
                    setCut("piece");
                    setPicked(p);
                    if (!mark(p)) put(p, { length: 0, width: 0 });
                  }
            }
          />
        </div>
        <div className="flex w-[clamp(340px,34vw,560px)] shrink-0 flex-col border-rule border-l bg-sheet">
          <div className="min-h-0 grow overflow-y-auto px-6 pt-5 pb-3">
            {share !== null ? (
              <div role="status">
                <h1 className="font-bold text-[26px] leading-[1.2]">Trying the pieces that are left</h1>
                <div className="mt-5 h-[4px] w-full bg-rule">
                  <div className="h-full bg-chalk" style={{ width: `${Math.round(share * 100)}%` }} />
                </div>
              </div>
            ) : x ? (
              <Result
                x={x}
                ways={ways ?? []}
                way={way}
                onWay={setWay}
                title={title}
                nothing={nothing ?? false}
                told={spoken}
                currency={currency}
                unit={unit}
                tagged={tagged}
                bar={bar ?? false}
              />
            ) : (
              <>
                <h1 className="font-bold text-[26px] leading-[1.2]">What went wrong?</h1>
                <div className="mt-4">
                  <Seg
                    label="What went wrong"
                    value={cut}
                    options={[
                      ["piece", "A piece is spoiled"],
                      ["cut", "The last cut is off"],
                    ]}
                    onChange={setCut}
                  />
                </div>
                {cut === "cut" ? (
                  last ? (
                    <div className="mt-5 text-[17px] leading-[1.5]">
                      <p>
                        Cut {done}, {kind.toLowerCase()}, was planned at{" "}
                        <b className="num font-semibold">{show(last.fence, unit)}</b>
                        {frees(plan, sheet, last).length > 0 &&
                          ` for ${frees(plan, sheet, last).join(" and ")}`}
                        .
                      </p>
                      <label htmlFor="really" className="mt-4 block">
                        <span className="block text-pencil">
                          {last.trim
                            ? "Taken off the edge, as it is now"
                            : "Measure the piece that came off at the fence"}
                        </span>
                        <SizeInput
                          id="really"
                          key={`${mi}/${si}`}
                          className="field num mt-1 !h-[52px] !w-[220px] text-right !text-[26px]"
                          value={wrong?.sheet[0] === mi && wrong.sheet[1] === si ? wrong.fence : 0}
                          unit={unit}
                          placeholder={show(last.fence, unit)}
                          onProblem={(why) => setBad(why ?? "")}
                          onValue={(fence) => {
                            const off = fence > 0 && fence !== last.fence;
                            setWrong(off ? { sheet: [mi, si], fence } : null);
                            // The pieces of this sheet are other pieces now.
                            setMarks((all) =>
                              all.filter((k) => !(k.of.material === m.material.id && k.of.sheet === si)),
                            );
                            setPicked(null);
                          }}
                        />
                      </label>
                      {wrong && (
                        <p className="mt-3 text-pencil">The bench shows the pieces as they really are now.</p>
                      )}
                    </div>
                  ) : (
                    <p className="mt-5 max-w-[44ch] text-[17px] text-pencil leading-[1.5]">
                      {sheet.closed
                        ? "This one is no longer on the saw. Mark its pieces instead."
                        : "Tick the cut first, then say where it went."}
                    </p>
                  )
                ) : (
                  <p className="mt-5 max-w-[44ch] text-[17px] leading-[1.5]">
                    Click every piece that cannot be used as planned. Good parts stay good, whatever happens
                    to the others.
                  </p>
                )}
                {marks.length > 0 && (
                  <ul className="mt-5 border-rule border-t">
                    {marks.map((k) => {
                      const on = pickedMark === k;
                      const whole = k.of.rect;
                      const good = k.length > 0 && (bar || k.width > 0);
                      return (
                        <li
                          key={`${k.of.material}/${k.of.sheet}/${whole.x}/${whole.y}`}
                          className={`border-rule border-b px-2 py-3 text-[15px] ${on ? "bg-chalk-wash" : ""}`}
                        >
                          <div className="flex items-baseline justify-between gap-3">
                            <b className="min-w-0 truncate font-semibold">{nameOf(plan, k.of)}</b>
                            <span className="num shrink-0">
                              {bar ? show(whole.l, unit) : pair(whole.l, whole.w, unit)}
                            </span>
                          </div>
                          <div className="mt-2 flex flex-wrap items-center gap-2">
                            <Seg
                              label={`State of ${nameOf(plan, k.of)}`}
                              value={good ? "good" : "lost"}
                              options={[
                                ["lost", "Spoiled"],
                                ["good", "Partly good"],
                              ]}
                              onChange={(v) =>
                                put(
                                  k.of,
                                  v === "lost"
                                    ? { length: 0, width: 0 }
                                    : { length: whole.l, width: whole.w },
                                )
                              }
                            />
                            <Button look="quiet" onClick={() => put(k.of, null)}>
                              It is fine
                            </Button>
                          </div>
                          {good && (
                            <div className="mt-2 flex items-center gap-2">
                              Good for
                              <span className="w-[92px]">
                                <SizeInput
                                  value={k.length}
                                  unit={unit}
                                  aria-label="Good length"
                                  onProblem={(why) => setBad(why ?? "")}
                                  onValue={(v) => put(k.of, { length: Math.min(v, whole.l) })}
                                />
                              </span>
                              {!bar && (
                                <>
                                  by
                                  <span className="w-[92px]">
                                    <SizeInput
                                      value={k.width}
                                      unit={unit}
                                      aria-label="Good width"
                                      onProblem={(why) => setBad(why ?? "")}
                                      onValue={(v) => put(k.of, { width: Math.min(v, whole.w) })}
                                    />
                                  </span>
                                </>
                              )}
                            </div>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </>
            )}
            {bad && (
              <p role="alert" className="mt-4 max-w-[48ch] text-[15px] text-red leading-[1.45]">
                {bad}
              </p>
            )}
          </div>
          <div className="flex shrink-0 flex-col gap-2 border-rule border-t px-6 py-4">
            {share !== null ? (
              <Button className="!h-[52px]" onClick={() => void api.stopPlanning(false)}>
                Use the best so far
              </Button>
            ) : x ? (
              <div className="flex gap-3">
                <Button className="!h-[60px] !px-5 !text-[17px]" onClick={leave}>
                  Back
                </Button>
                {!nothing && (
                  <button
                    type="button"
                    className="btn btn-main !h-[60px] min-w-0 grow !text-[20px]"
                    onClick={() => void takeWay(way, x).then((ok) => ok && onDone(x.next ?? null))}
                  >
                    Use this plan
                  </button>
                )}
              </div>
            ) : (
              <>
                <button
                  type="button"
                  className="btn btn-main !h-[60px] w-full !text-[20px]"
                  disabled={!spoken || bench === null}
                  onClick={() => void work()}
                >
                  Plan from what is left
                </button>
                {open.canGoBack && (
                  <Button look="quiet" onClick={() => void goBack().then(() => onDone(null))}>
                    Go back to the plan before the last change
                  </Button>
                )}
              </>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}

function nameOf(plan: NonNullable<ReturnType<typeof useApp.getState>["open"]>["plan"], p: Lying) {
  const s = plan?.materials.find((m) => m.material.id === p.material)?.sheets[p.sheet];
  const q = typeof p.part !== "number" ? undefined : s?.placed[p.part];
  const part = q && plan?.parts.find((x) => x.id === q.partId);
  if (!part) return p.busy ? "Piece with cuts to come" : "Leftover";
  return `${part.label || "Part"}${part.qty > 1 ? `, ${q.copy} of ${part.qty}` : ""}`;
}

type Tagged = {
  tag: string;
  material: { id: string; name: string };
  length: number;
  width: number;
  makes: string;
};

function Result({
  x,
  ways,
  way,
  onWay,
  title,
  nothing,
  told,
  currency,
  unit,
  tagged,
  bar,
}: {
  x: Way;
  ways: Way[];
  way: number;
  onWay: (n: number) => void;
  title: React.RefObject<HTMLHeadingElement | null>;
  nothing: boolean;
  told: boolean;
  currency: string;
  unit: "mm" | "in";
  tagged: Tagged[];
  bar: boolean;
}) {
  const one = bar ? "length" : "sheet";
  const head = nothing
    ? "The rest is planned well already"
    : x.missing > 0
      ? `${count(x.missing, "part")} ${x.missing === 1 ? "finds" : "find"} no wood`
      : x.sheets > 0
        ? `${count(x.sheets, `more ${one}`)} needed`
        : x.sheets < 0
          ? `${count(-x.sheets, one)} saved`
          : `No new ${one} needed`;
  const cash = money(Math.abs(x.cost), currency);
  return (
    <>
      <h1
        ref={title}
        tabIndex={-1}
        className={`font-bold text-[clamp(26px,2.8vw,40px)] leading-[1.1] outline-none ${
          x.missing > 0 ? "text-red" : x.sheets > 0 ? "" : "text-done"
        }`}
      >
        {head}
      </h1>
      {ways.length > 1 && (
        <div className="mt-4">
          <Seg
            label="How much to change"
            value={String(way)}
            options={[
              ["0", "Save the most"],
              ["1", "Change the least"],
            ]}
            onChange={(v) => onWay(Number(v))}
          />
        </div>
      )}
      <ul className="mt-4 space-y-1 text-[17px] leading-[1.45]">
        {x.cost !== 0 && <li>{x.cost > 0 ? `${cash} more for stock` : `${cash} less for stock`}</li>}
        {x.again > 0 && <li>{count(x.again, "spoiled part is", "spoiled parts are")} made again</li>}
        {x.pieces > 0 && (
          <li>
            {count(x.pieces, "piece")} from the bench {x.pieces === 1 ? "is" : "are"} cut again
          </li>
        )}
        {x.changed > 0 && (
          <li>{count(x.changed, `${one} not begun is`, `${one}s not begun are`)} planned anew</li>
        )}
        {nothing && <li>Kerfline found nothing better for what is left.</li>}
        {told && x.pieces === 0 && x.missing === 0 && <li>What is left on the bench stays as offcuts.</li>}
        {x.missing > 0 && <li>Put more stock on hand, or allow buying, in the stock room.</li>}
      </ul>
      {tagged.length > 0 && (
        <>
          <h2 className="mt-6 font-bold text-[17px]">Write these numbers on the pieces</h2>
          <ul className="mt-2 border-rule border-t text-[15px]">
            {tagged.map((t) => (
              <li
                key={`${t.material.id}/${t.tag}`}
                className="grid grid-cols-[40px_1fr] items-baseline gap-x-3 border-rule border-b py-2"
              >
                <b className="num bg-chalk text-center text-[17px] text-on-chalk">{t.tag}</b>
                <span>
                  <span className="num font-medium">
                    {bar ? show(t.length, unit) : pair(t.length, t.width, unit)}
                  </span>
                  <span className="block text-pencil">becomes {t.makes}</span>
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}
