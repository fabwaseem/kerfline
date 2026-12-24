// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { FileDown, Plus, Printer, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Blank, Bones, Button } from "@/components/ui/basics";
import { CountInput, MoneyInput, PercentInput, TextInput } from "@/components/ui/inputs";
import { count, money, percent } from "@/lib/format";
import { api, type Extra, message, type Costs as Sums } from "@/lib/ipc";
import { edit, go, plan, useApp, view } from "@/lib/store";
import { pair } from "@/lib/units";
import { exportAs } from "@/shell/Palette";

const ROW = "grid min-h-[32px] items-center border-rule border-b";
const STOCK = `${ROW} grid-cols-[minmax(150px,1fr)_60px_72px_52px_84px_92px] gap-2 px-2`;
const EXTRA = `${ROW} grid-cols-[minmax(150px,1fr)_64px_96px_92px_32px] gap-1`;

export function Costs() {
  const open = useApp((s) => s.open);
  const saving = useApp((s) => s.saving);
  const currency = useApp((s) => s.boot?.setup.currency ?? "EUR");
  const [c, setC] = useState<Sums | null | undefined>();
  const [bad, setBad] = useState("");
  const id = open?.id;
  const planned = open?.plan?.madeAt;
  // biome-ignore lint/correctness/useExhaustiveDependencies: read again once a change is saved or planned
  useEffect(() => {
    if (!id || saving) return;
    let on = true;
    api.costs(id).then(
      (x) => {
        if (!on) return;
        setC(x);
        setBad("");
      },
      (e) => on && setBad(message(e)),
    );
    return () => {
      on = false;
    };
  }, [id, saving, planned]);
  if (!open) return null;
  if (bad) return <Blank title="The costs could not be worked out">{bad}</Blank>;
  if (c === undefined) return <Bones />;
  if (c === null)
    return (
      <Blank
        title="Costs follow from the plan"
        action={
          <Button
            look="main"
            onClick={() => (open.job.parts.length ? void plan(6) : useApp.setState({ tab: "parts" }))}
          >
            {open.job.parts.length ? "Plan cuts" : "Add parts"}
          </Button>
        }
      >
        Once the cuts are planned, Kerfline knows how many sheets, lengths and metres of tape the job takes.
      </Blank>
    );
  const k = open.job.costing;
  const unit = open.job.unit;
  const locked = open.cutAt !== null;
  const cost = (x: Partial<typeof k>) => edit((j) => ({ ...j, costing: { ...j.costing, ...x } }));
  const extra = (i: string, x: Partial<Extra>) =>
    cost({ extras: k.extras.map((e) => (e.id === i ? { ...e, ...x } : e)) });
  const cash = (n: number) => money(n, currency);
  const buys = c.stock.reduce((n, b) => n + b.buy, 0);
  return (
    <div className="flex h-full">
      <div className="min-w-0 grow overflow-y-auto bg-sheet px-5 pb-8">
        <Head
          title="Stock"
          action={
            <span className="flex gap-1">
              <Button look="quiet" icon={FileDown} onClick={() => exportAs("shopping")}>
                Shopping list as CSV
              </Button>
              <Button
                look="quiet"
                icon={Printer}
                onClick={() => useApp.setState({ dialog: { kind: "print", first: "shopping" } })}
              >
                Print it
              </Button>
            </span>
          }
        >
          {buys ? `Buy ${count(buys, "piece")}` : "Everything is on hand"}
          {c.offcutsUsed > 0 && `, use ${count(c.offcutsUsed, "offcut")} from the rack`}
        </Head>
        <div className={`${STOCK} text-pencil text-sm`}>
          <span>Material and size</span>
          <span className="text-right">Needed</span>
          <span className="text-right">On hand</span>
          <span className="text-right">Buy</span>
          <span className="text-right">Each</span>
          <span className="text-right">Cost</span>
        </div>
        {c.stock.map((b) => (
          <div key={`${b.material}${b.name}${b.length}/${b.width}`} className={STOCK}>
            <span className="min-w-0 py-1">
              <span className="block truncate" title={b.material}>
                {b.material}
              </span>
              <span className="num text-pencil text-sm">{pair(b.length, b.width, unit)}</span>
            </span>
            <span className="text-right">{b.need}</span>
            <span className="text-right">{b.onHand}</span>
            <span className={`text-right ${b.buy ? "font-semibold" : "text-pencil"}`}>{b.buy}</span>
            <span className="text-right">
              {b.cost ? cash(b.cost) : <span className="text-pencil">no price</span>}
            </span>
            <span className="text-right">{cash(b.need * b.cost)}</span>
          </div>
        ))}
        {c.stock.length === 0 && (
          <p className="py-2 text-pencil">
            {c.offcutsUsed ? "This job is cut from offcuts only." : "The plan uses no stock."}
          </p>
        )}
        {c.groups.length > 1 && c.material > 0 && (
          <>
            <Head title="Stock by cabinet">each with its share of the waste</Head>
            {c.groups.map((g) => (
              <div key={g.name} className={`${ROW} grid-cols-[minmax(150px,1fr)_110px_92px] gap-2 px-2`}>
                <span className="truncate" title={g.name}>
                  {g.name || <span className="text-pencil">Other parts</span>}
                </span>
                <span className="text-right">{count(g.parts, "part")}</span>
                <span className="text-right">{cash(g.stock)}</span>
              </div>
            ))}
          </>
        )}
        {c.tapes.length > 0 && (
          <>
            <Head title="Edge tape">with 10% to spare for ends</Head>
            {c.tapes.map((t) => (
              <div
                key={t.name}
                className={`${ROW} grid-cols-[minmax(150px,1fr)_110px_110px_92px] gap-2 px-2`}
              >
                <span className="truncate" title={t.name}>
                  {t.name}
                </span>
                <span className="text-right">
                  <span className="num">
                    {unit === "mm" ? (t.gross / 1e9).toFixed(1) : (t.gross / 304_800_000).toFixed(1)}
                  </span>{" "}
                  {unit === "mm" ? "m" : "ft"}
                </span>
                <span className="text-right">
                  {t.costPerM ? `${cash(t.costPerM)} a metre` : <span className="text-pencil">no price</span>}
                </span>
                <span className="text-right">{cash(t.amount)}</span>
              </div>
            ))}
          </>
        )}
        <Head
          title="Hardware and other things"
          action={
            !locked && (
              <Button
                look="quiet"
                icon={Plus}
                onClick={() =>
                  cost({ extras: [...k.extras, { id: crypto.randomUUID(), name: "", qty: 1, cost: 0 }] })
                }
              >
                Add
              </Button>
            )
          }
        />
        {k.extras.map((e) => (
          <div key={e.id} className={EXTRA}>
            <TextInput
              className="cell !h-[31px]"
              value={e.name}
              placeholder="Hinges, screws, delivery"
              aria-label="What"
              disabled={locked}
              onValue={(name) => extra(e.id, { name })}
            />
            <CountInput
              className="cell num !h-[31px] text-right"
              value={e.qty}
              aria-label={`Quantity of ${e.name}`}
              disabled={locked}
              onValue={(qty) => extra(e.id, { qty })}
            />
            <MoneyInput
              className="cell num !h-[31px] text-right"
              value={e.cost}
              currency={currency}
              aria-label={`Price of one ${e.name}`}
              disabled={locked}
              onValue={(x) => extra(e.id, { cost: x })}
            />
            <span className="pr-1 text-right">{cash(e.qty * e.cost)}</span>
            {!locked && (
              <Button
                look="quiet"
                icon={Trash2}
                aria-label={`Remove ${e.name || "this line"}`}
                onClick={() => cost({ extras: k.extras.filter((x) => x.id !== e.id) })}
              />
            )}
          </div>
        ))}
        {k.extras.length === 0 && <p className="py-2 text-pencil">Hinges, runners, finish, delivery.</p>}
        <Head title="Note on the quote" />
        <textarea
          className="field max-w-[640px]"
          rows={3}
          maxLength={2000}
          disabled={locked}
          aria-label="Note on the quote"
          placeholder="What is included, how long the price holds, when you can deliver"
          value={k.note}
          onChange={(e) => edit((j) => ({ ...j, costing: { ...j.costing, note: e.target.value } }), "note")}
        />
      </div>
      <aside
        aria-label="Quote"
        className="flex w-[clamp(280px,28vw,380px)] shrink-0 flex-col overflow-y-auto border-rule border-l bg-film px-4 pb-4"
      >
        <Head title="Quote" />
        <Sum name="Sheets and lengths">{cash(c.material)}</Sum>
        <Sum name="Edge tape">{cash(c.tape)}</Sum>
        <Sum name="Hardware and other">{cash(c.extras)}</Sum>
        <Sum
          name={
            <span className="flex items-center gap-1">
              Labour
              <span className="w-[44px]">
                <HoursInput value={k.minutes} disabled={locked} onValue={(minutes) => cost({ minutes })} />
              </span>
              <span className="whitespace-nowrap">h at</span>
              <span className="w-[58px]">
                <MoneyInput
                  value={k.rate}
                  currency={currency}
                  aria-label="Price of an hour"
                  disabled={locked}
                  onValue={(rate) => cost({ rate })}
                />
              </span>
            </span>
          }
        >
          {cash(c.labour)}
        </Sum>
        <Sum name="Your cost" strong>
          {cash(c.subtotal)}
        </Sum>
        <Sum
          name={
            <span className="flex items-center gap-1.5">
              Markup
              <span className="w-[60px]">
                <PercentInput
                  value={k.markup}
                  aria-label="Markup in percent"
                  disabled={locked}
                  onValue={(markup) => cost({ markup })}
                />
              </span>
              %
            </span>
          }
        >
          {cash(c.markup)}
        </Sum>
        <Sum name="Price before tax" strong>
          {cash(c.net)}
        </Sum>
        <Sum
          name={
            <span className="flex items-center gap-1.5">
              Tax
              <span className="w-[60px]">
                <PercentInput
                  value={k.tax}
                  aria-label="Tax in percent"
                  disabled={locked}
                  onValue={(tax) => cost({ tax })}
                />
              </span>
              %
            </span>
          }
        >
          {cash(c.tax)}
        </Sum>
        <div className="flex items-baseline justify-between py-3">
          <span className="font-semibold text-lg">Total</span>
          <span className="font-bold text-xl">{cash(c.total)}</span>
        </div>
        {c.subtotal > 0 && c.net > 0 && (
          <p className="text-pencil text-sm">
            {percent(c.markup / c.net)} of the price before tax is margin. The client's copy shows the total
            and not your costs.
          </p>
        )}
        {c.unpriced.length > 0 && (
          <div role="status" className="mt-3 bg-chalk-wash px-3 py-2">
            <p>
              The total is too low: {c.unpriced.slice(0, 3).join(", ")}
              {c.unpriced.length > 3 && ` and ${c.unpriced.length - 3} more`}{" "}
              {c.unpriced.length === 1 ? "has" : "have"} no price.
            </p>
            <button
              type="button"
              className="mt-1 text-chalk underline underline-offset-2"
              onClick={() => {
                const m = useApp.getState().room?.materials.find((x) => c.unpriced[0]?.startsWith(x.name));
                if (m) view.set("room", m.id);
                void go("room");
              }}
            >
              Add prices in the stock room
            </button>
          </div>
        )}
        <Button
          look="main"
          icon={Printer}
          className="mt-4 !h-[32px]"
          onClick={() => useApp.setState({ dialog: { kind: "print", first: "quote" } })}
        >
          Print or save the quote
        </Button>
      </aside>
    </div>
  );
}

function Head({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex min-h-[28px] items-baseline gap-3 border-edge border-b pt-5 pb-1">
      <h2 className="shrink-0 font-bold text-lg">{title}</h2>
      <span className="min-w-0 truncate text-pencil">{children}</span>
      <span className="ml-auto shrink-0">{action}</span>
    </div>
  );
}

const Sum = ({ name, children, strong }: { name: ReactNode; children: ReactNode; strong?: boolean }) => (
  <div
    className={`flex min-h-[34px] items-center justify-between gap-2 border-rule border-b ${strong ? "font-semibold" : ""}`}
  >
    <span>{name}</span>
    <span className="shrink-0">{children}</span>
  </div>
);

/** Hours as people write them, `6.5` or `6:30`, kept as minutes. */
function HoursInput({
  value,
  onValue,
  disabled,
}: {
  value: number;
  onValue: (v: number) => void;
  disabled: boolean;
}) {
  const shown = value ? String(Math.round((value / 60) * 100) / 100) : "";
  const [text, setText] = useState(shown);
  const [bad, setBad] = useState(false);
  useEffect(() => {
    setText(shown);
    setBad(false);
  }, [shown]);
  const commit = () => {
    const t = text.trim();
    const clock = /^(\d{1,4}):([0-5]\d)$/.exec(t);
    const n = clock ? Number(clock[1]) * 60 + Number(clock[2]) : Math.round(Number(t.replace(",", ".")) * 60);
    if (!(n >= 0 && n < 600_000)) return setBad(true);
    if (n !== value) onValue(n);
    else setText(shown);
  };
  return (
    <input
      className="field num text-right"
      aria-label="Hours of work"
      aria-invalid={bad || undefined}
      title={bad ? "Enter hours such as 6.5 or 6:30." : undefined}
      placeholder="0"
      disabled={disabled}
      value={text}
      onFocus={(e) => e.currentTarget.select()}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}
