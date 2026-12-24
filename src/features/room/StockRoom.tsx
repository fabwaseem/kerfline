// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Ellipsis, Plus, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Swatch } from "@/components/Swatch";
import { Blank, Bones, Button, Field, Seg } from "@/components/ui/basics";
import { CountInput, MoneyInput, Pick, SizeInput, TextInput } from "@/components/ui/inputs";
import { Drop } from "@/components/ui/overlay";
import { count, money } from "@/lib/format";
import {
  api,
  type Finish,
  type Kind,
  type Material,
  type Offcut,
  type Room,
  type SheetGrain,
  type Tape,
  type Unit,
} from "@/lib/ipc";
import { act, loadRoom, say, useApp, view } from "@/lib/store";
import { MM, pair, show } from "@/lib/units";

const FINISHES: { value: Finish; label: string }[] = [
  { value: "birch", label: "Birch" },
  { value: "oak", label: "Oak" },
  { value: "walnut", label: "Walnut" },
  { value: "pine", label: "Pine" },
  { value: "mdf", label: "MDF" },
  { value: "white", label: "White board" },
  { value: "metal", label: "Metal" },
];
const GRAINS: [SheetGrain, string][] = [
  ["length", "Along the length"],
  ["width", "Along the width"],
  ["none", "None"],
];

const put = (f: () => Promise<unknown>) =>
  act(async () => {
    await f();
    await loadRoom();
  });
const drop = (kind: "material" | "offcut" | "tape", id: string, name: string) =>
  act(async () => {
    await api.deleteThing(kind, id, false);
    await loadRoom();
    say(`${name} deleted`, { label: "Undo", run: () => void put(() => api.deleteThing(kind, id, true)) });
  });

export function StockRoom() {
  const room = useApp((s) => s.room);
  const setup = useApp((s) => s.boot?.setup);
  const [at, setAt] = useState(view.get("room") ?? "");
  if (!room || !setup) return <Bones />;
  const unit = setup.unit;
  const open = (id: string) => {
    view.set("room", id);
    setAt(id);
  };
  const material = room.materials.find((m) => m.id === at);
  const place = at === "tapes" || at === "offcuts" || material ? at : (room.materials[0]?.id ?? "offcuts");
  const m = room.materials.find((x) => x.id === place);
  const add = (kind: Kind) =>
    void act(async () => {
      const mm = unit === "mm";
      const id = await api.saveMaterial({
        id: "",
        name: kind === "sheet" ? "New sheet material" : "New timber or profile",
        kind,
        finish: kind === "sheet" ? "birch" : "pine",
        thickness: mm ? 18 * MM : 19_050_000,
        grain: "length",
        kerf: mm ? 3 * MM : 3_175_000,
        trim: { left: 0, right: 0, top: 0, bottom: 0 },
        keepLength: mm ? 300 * MM : 304_800_000,
        keepWidth: kind === "sheet" ? (mm ? 100 * MM : 101_600_000) : 0,
        sizes: [
          {
            id: "",
            name: "",
            length: mm ? (kind === "sheet" ? 2440 : 3000) * MM : 2_438_400_000,
            width: kind === "sheet" ? (mm ? 1220 * MM : 1_219_200_000) : 0,
            cost: 0,
            onHand: 0,
            buy: true,
          },
        ],
      });
      await loadRoom();
      open(id);
      setTimeout(() => document.querySelector<HTMLInputElement>("[data-name]")?.focus(), 60);
    });
  const row = (id: string, name: string, side: ReactNode, mark?: ReactNode) => (
    <button
      key={id}
      type="button"
      aria-current={place === id ? "page" : undefined}
      className={`flex h-[32px] w-full items-center gap-2 px-4 text-left ${place === id ? "bg-chalk-wash font-semibold" : "hover:bg-film-deep"}`}
      onClick={() => open(id)}
    >
      {mark}
      <span className="min-w-0 grow truncate" title={name}>
        {name}
      </span>
      <span className="shrink-0 font-normal text-pencil text-sm">{side}</span>
    </button>
  );
  const group = (kind: Kind, title: string) => (
    <>
      <div className="flex items-center justify-between pt-3 pr-2 pl-4">
        <h2 className="text-pencil text-sm">{title}</h2>
        <Button
          look="quiet"
          icon={Plus}
          hint={kind === "sheet" ? "Add a sheet material" : "Add timber, pipe or trim"}
          onClick={() => add(kind)}
        />
      </div>
      {room.materials
        .filter((x) => x.kind === kind)
        .map((x) =>
          row(x.id, x.name, x.sizes.reduce((n, s) => n + s.onHand, 0) || "", <Swatch finish={x.finish} />),
        )}
    </>
  );
  return (
    <div className="flex h-full">
      <nav
        aria-label="Stock room"
        className="w-[clamp(210px,23vw,290px)] shrink-0 overflow-y-auto border-rule border-r bg-film pb-3"
      >
        {group("sheet", "Sheets")}
        {group("length", "Timber, pipe and trim")}
        <div className="mt-4 border-rule border-t pt-2">
          {row("offcuts", "Offcut rack", room.offcuts.length || "")}
          {row("tapes", "Edge tape", room.tapes.length || "")}
        </div>
      </nav>
      <section className="min-w-0 grow overflow-y-auto bg-sheet px-6 pt-4 pb-10">
        {place === "tapes" ? (
          <Tapes room={room} unit={unit} currency={setup.currency} />
        ) : place === "offcuts" ? (
          <Offcuts room={room} unit={unit} />
        ) : m ? (
          <Editor key={m.id} m={m} room={room} unit={unit} currency={setup.currency} />
        ) : (
          <Blank
            title="No material yet"
            action={
              <Button look="main" icon={Plus} onClick={() => add("sheet")}>
                Add a sheet material
              </Button>
            }
          >
            Add the sheets and timber you buy, with their sizes and prices.
          </Blank>
        )}
      </section>
    </div>
  );
}

const Title = ({ children, note, action }: { children: ReactNode; note?: ReactNode; action?: ReactNode }) => (
  <div className="mt-7 flex min-h-[32px] items-baseline gap-3 border-edge border-b pb-1">
    <h2 className="shrink-0 font-bold text-lg">{children}</h2>
    <span className="min-w-0 truncate text-pencil">{note}</span>
    <span className="ml-auto shrink-0">{action}</span>
  </div>
);

function Editor({ m, room, unit, currency }: { m: Material; room: Room; unit: Unit; currency: string }) {
  const save = (c: Partial<Material>) => void put(() => api.saveMaterial({ ...m, ...c }));
  const sheet = m.kind === "sheet";
  const cuts = room.offcuts.filter((o) => o.materialId === m.id);
  const COLS = sheet
    ? "grid-cols-[minmax(90px,1fr)_96px_96px_100px_80px_96px_34px]"
    : "grid-cols-[minmax(90px,1fr)_96px_100px_80px_96px_34px]";
  const size = (id: string, c: Partial<Material["sizes"][number]>) =>
    save({ sizes: m.sizes.map((s) => (s.id === id ? { ...s, ...c } : s)) });
  const last = m.sizes.at(-1);
  return (
    <div className="max-w-[860px]">
      <div className="flex items-start gap-3">
        <TextInput
          data-name
          className="field !h-[34px] font-bold !text-lg"
          aria-label="Name of the material"
          maxLength={120}
          value={m.name}
          onValue={(name) => save({ name })}
        />
        <Drop
          align="end"
          trigger={<Button className="!h-[34px] !w-[34px]" icon={Ellipsis} aria-label="More" />}
          acts={[
            {
              label: "Duplicate",
              run: () =>
                void put(() =>
                  api.saveMaterial({
                    ...m,
                    id: "",
                    name: `${m.name}, copy`,
                    sizes: m.sizes.map((s) => ({ ...s, id: "" })),
                  }),
                ),
            },
            { label: "Delete", icon: Trash2, run: () => void drop("material", m.id, m.name) },
          ]}
        />
      </div>
      <Title
        note={sheet ? "Length runs left to right in the drawings" : "The lengths you can buy"}
        action={
          <Button
            look="quiet"
            icon={Plus}
            onClick={() =>
              save({
                sizes: [
                  ...m.sizes,
                  last
                    ? { ...last, id: "", name: "", cost: 0, onHand: 0 }
                    : {
                        id: "",
                        name: "",
                        length: 2440 * MM,
                        width: sheet ? 1220 * MM : 0,
                        cost: 0,
                        onHand: 0,
                        buy: true,
                      },
                ],
              })
            }
          >
            Add a size
          </Button>
        }
      >
        {sheet ? "Sheet sizes" : "Lengths"}
      </Title>
      <div className={`grid ${COLS} text-sm`}>
        {["Name", "Length", ...(sheet ? ["Width"] : []), "Price", "On hand", "Can be bought", ""].map(
          (h, i) => (
            <div
              key={h}
              className={`th !px-1 ${i > 0 && h !== "Can be bought" ? "justify-end" : ""} ${h === "Can be bought" ? "justify-center" : ""}`}
            >
              {h}
            </div>
          ),
        )}
      </div>
      {m.sizes.map((s) => {
        const name = s.name || pair(s.length, s.width, unit);
        return (
          <div key={s.id} className={`grid ${COLS} h-[32px] items-center border-rule border-b`}>
            <TextInput
              className="cell"
              aria-label={`Name of ${name}`}
              placeholder="Full sheet"
              value={s.name}
              onValue={(v) => size(s.id, { name: v })}
            />
            <SizeInput
              className="cell num text-right"
              aria-label={`Length of ${name}`}
              value={s.length}
              unit={unit}
              onValue={(length) => size(s.id, { length })}
            />
            {sheet && (
              <SizeInput
                className="cell num text-right"
                aria-label={`Width of ${name}`}
                value={s.width}
                unit={unit}
                onValue={(width) => size(s.id, { width })}
              />
            )}
            <MoneyInput
              className="cell num text-right"
              aria-label={`Price of ${name}`}
              currency={currency}
              value={s.cost}
              onValue={(cost) => size(s.id, { cost })}
            />
            <CountInput
              className="cell num text-right"
              aria-label={`Number of ${name} on hand`}
              max={100000}
              value={s.onHand}
              onValue={(onHand) => size(s.id, { onHand })}
            />
            <span className="text-center">
              <input
                type="checkbox"
                className="size-[14px]"
                aria-label={`${name} can be bought`}
                checked={s.buy}
                onChange={(e) => size(s.id, { buy: e.target.checked })}
              />
            </span>
            <Button
              look="quiet"
              icon={Trash2}
              aria-label={`Remove ${name}`}
              onClick={() => save({ sizes: m.sizes.filter((x) => x.id !== s.id) })}
            />
          </div>
        );
      })}
      {m.sizes.length === 0 && (
        <p className="py-2 text-pencil">No sizes yet. Without one, only offcuts can be used.</p>
      )}

      <Title note="Applies to every plan with this material">At the saw</Title>
      <div className="mt-3 grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-4 gap-y-3">
        <Field label="Width of the saw cut">
          <SizeInput zero="0" value={m.kerf} unit={unit} onValue={(kerf) => save({ kerf })} />
        </Field>
        <Field label="Trim off left">
          <SizeInput
            zero="0"
            value={m.trim.left}
            unit={unit}
            onValue={(left) => save({ trim: { ...m.trim, left } })}
          />
        </Field>
        <Field label="Trim off right">
          <SizeInput
            zero="0"
            value={m.trim.right}
            unit={unit}
            onValue={(right) => save({ trim: { ...m.trim, right } })}
          />
        </Field>
        {sheet && (
          <>
            <Field label="Trim off top">
              <SizeInput
                zero="0"
                value={m.trim.top}
                unit={unit}
                onValue={(top) => save({ trim: { ...m.trim, top } })}
              />
            </Field>
            <Field label="Trim off bottom">
              <SizeInput
                zero="0"
                value={m.trim.bottom}
                unit={unit}
                onValue={(bottom) => save({ trim: { ...m.trim, bottom } })}
              />
            </Field>
          </>
        )}
        <Field label={sheet ? "Keep offcuts from, length" : "Keep offcuts from"}>
          <SizeInput
            zero="0"
            value={m.keepLength}
            unit={unit}
            onValue={(keepLength) => save({ keepLength })}
          />
        </Field>
        {sheet && (
          <Field label="Keep offcuts from, width">
            <SizeInput
              zero="0"
              value={m.keepWidth}
              unit={unit}
              onValue={(keepWidth) => save({ keepWidth })}
            />
          </Field>
        )}
      </div>

      <Title>The board</Title>
      <div className="mt-3 flex flex-wrap items-start gap-x-6 gap-y-3">
        <Field label="Drawn as" className="w-[170px]">
          <Pick
            label="Drawn as"
            value={m.finish}
            options={FINISHES}
            onValue={(f) => save({ finish: f as Finish })}
          />
        </Field>
        <Field label="Thickness" className="w-[110px]">
          <SizeInput zero="0" value={m.thickness} unit={unit} onValue={(thickness) => save({ thickness })} />
        </Field>
        {sheet && (
          <div>
            <span className="mb-1 block text-pencil text-sm">Grain</span>
            <Seg label="Grain" value={m.grain} options={GRAINS} onChange={(grain) => save({ grain })} />
          </div>
        )}
      </div>

      <Title
        action={<AddOffcut material={m.id} unit={unit} />}
        note={cuts.length ? count(cuts.length, "piece") : undefined}
      >
        Offcuts of this material
      </Title>
      <OffcutRows list={cuts} room={room} unit={unit} />
    </div>
  );
}

const AddOffcut = ({ material, unit }: { material: string; unit: Unit }) => (
  <Button
    look="quiet"
    icon={Plus}
    onClick={() =>
      void put(() =>
        api.saveOffcut({
          id: "",
          materialId: material,
          tag: "",
          length: unit === "mm" ? 600 * MM : 609_600_000,
          width: unit === "mm" ? 400 * MM : 406_400_000,
          note: "",
        }),
      )
    }
  >
    Add an offcut
  </Button>
);

const OFF = "grid grid-cols-[70px_96px_96px_minmax(100px,1fr)_minmax(120px,1fr)_34px] border-rule border-b";
function OffcutRows({ list, room, unit, all }: { list: Offcut[]; room: Room; unit: Unit; all?: boolean }) {
  if (!list.length)
    return (
      <p className="max-w-[60ch] py-2 text-pencil">
        Nothing on the rack. When a job is marked as cut, the pieces worth keeping are put here with a number
        to write on them, and the next plan uses them first.
      </p>
    );
  const save = (o: Offcut, c: Partial<Offcut>) => void put(() => api.saveOffcut({ ...o, ...c }));
  return (
    <>
      <div className={`${OFF} text-sm`}>
        <div className="th !px-1">Number</div>
        <div className="th justify-end !px-1">Length</div>
        <div className="th justify-end !px-1">Width</div>
        <div className="th !px-2">{all ? "Material" : "Note"}</div>
        <div className="th !px-2">{all ? "Note" : ""}</div>
        <div />
      </div>
      {list.map((o) => {
        const m = room.materials.find((x) => x.id === o.materialId);
        const note = (
          <TextInput
            className="cell"
            aria-label={`Note on ${o.tag}`}
            maxLength={200}
            value={o.note}
            title={o.note}
            onValue={(v) => save(o, { note: v })}
          />
        );
        return (
          <div key={o.id} className={`${OFF} h-[32px] items-center`}>
            <TextInput
              className="cell font-semibold"
              aria-label={`Number of ${o.tag}`}
              maxLength={20}
              value={o.tag}
              onValue={(tag) => save(o, { tag })}
            />
            <SizeInput
              className="cell num text-right"
              aria-label={`Length of ${o.tag}`}
              value={o.length}
              unit={unit}
              onValue={(length) => save(o, { length })}
            />
            {m?.kind === "length" ? (
              <span />
            ) : (
              <SizeInput
                className="cell num text-right"
                aria-label={`Width of ${o.tag}`}
                value={o.width}
                unit={unit}
                onValue={(width) => save(o, { width })}
              />
            )}
            {all ? (
              <span className="truncate px-2" title={m?.name}>
                {m?.name ?? "Deleted material"}
              </span>
            ) : (
              note
            )}
            {all ? note : <span />}
            <Button
              look="quiet"
              icon={Trash2}
              aria-label={`Remove ${o.tag}`}
              onClick={() => void drop("offcut", o.id, `Offcut ${o.tag}`)}
            />
          </div>
        );
      })}
    </>
  );
}

function Offcuts({ room, unit }: { room: Room; unit: Unit }) {
  const [q, setQ] = useState("");
  const list = room.offcuts.filter((o) => {
    const m = room.materials.find((x) => x.id === o.materialId)?.name ?? "";
    return `${o.tag} ${m} ${o.note} ${show(o.length, unit)}`.toLowerCase().includes(q.toLowerCase());
  });
  return (
    <div className="max-w-[860px]">
      <div className="mb-2 flex items-center gap-3">
        <h1 className="grow font-bold text-lg">Offcut rack</h1>
        {room.offcuts.length > 0 && (
          <input
            data-find
            className="field !w-[200px]"
            placeholder="Find an offcut"
            aria-label="Find an offcut"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
        )}
        {room.materials.length > 0 && (
          <Drop
            align="end"
            trigger={<Button icon={Plus}>Add an offcut</Button>}
            acts={room.materials.map((m) => ({
              label: m.name,
              run: () =>
                void put(() =>
                  api.saveOffcut({
                    id: "",
                    materialId: m.id,
                    tag: "",
                    length: unit === "mm" ? 600 * MM : 609_600_000,
                    width: m.kind === "length" ? 0 : unit === "mm" ? 400 * MM : 406_400_000,
                    note: "",
                  }),
                ),
            }))}
          />
        )}
      </div>
      {q && !list.length ? (
        <p className="py-2 text-pencil">No offcut matches “{q}”.</p>
      ) : (
        <OffcutRows list={list} room={room} unit={unit} all />
      )}
    </div>
  );
}

function Tapes({ room, unit, currency }: { room: Room; unit: Unit; currency: string }) {
  const save = (t: Tape, c: Partial<Tape>) => void put(() => api.saveTape({ ...t, ...c }));
  const COLS = "grid grid-cols-[minmax(160px,1fr)_110px_130px_34px] border-rule border-b";
  return (
    <div className="max-w-[720px]">
      <div className="mb-2 flex items-center">
        <h1 className="grow font-bold text-lg">Edge tape</h1>
        <Button
          icon={Plus}
          onClick={() =>
            void put(() =>
              api.saveTape({
                id: "",
                name: "New edge tape",
                thickness: unit === "mm" ? MM : 1_000_000,
                costPerM: 0,
              }),
            )
          }
        >
          Add a tape
        </Button>
      </div>
      {room.tapes.length > 0 && (
        <div className={`${COLS} text-sm`}>
          <div className="th">Name</div>
          <div className="th justify-end">Thickness</div>
          <div className="th justify-end">Price a metre</div>
          <div />
        </div>
      )}
      {room.tapes.map((t) => (
        <div key={t.id} className={`${COLS} h-[32px] items-center`}>
          <TextInput
            className="cell"
            aria-label="Name of the tape"
            maxLength={120}
            value={t.name}
            onValue={(name) => save(t, { name })}
          />
          <SizeInput
            className="cell num text-right"
            aria-label={`Thickness of ${t.name}`}
            zero="0"
            value={t.thickness}
            unit={unit}
            onValue={(thickness) => save(t, { thickness })}
          />
          <MoneyInput
            className="cell num text-right"
            aria-label={`Price of a metre of ${t.name}`}
            currency={currency}
            value={t.costPerM}
            onValue={(costPerM) => save(t, { costPerM })}
          />
          <Button
            look="quiet"
            icon={Trash2}
            aria-label={`Remove ${t.name}`}
            onClick={() => void drop("tape", t.id, t.name)}
          />
        </div>
      ))}
      {room.tapes.length === 0 && (
        <p className="py-2 text-pencil">
          No tape yet. Add the edge banding you use, then pick it in the parts list.
        </p>
      )}
      <p className="mt-3 max-w-[60ch] text-pencil">
        The thickness counts when a job is set to cut parts smaller by their tape. For example,{" "}
        {money(120, currency)} a metre for a 1 mm edge.
      </p>
    </div>
  );
}
