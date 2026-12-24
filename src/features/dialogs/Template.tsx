// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useMemo, useState } from "react";
import { Button, Field } from "@/components/ui/basics";
import { CountInput, Pick, SizeInput, TextInput } from "@/components/ui/inputs";
import { Modal } from "@/components/ui/overlay";
import { count } from "@/lib/format";
import { api, type Block, type Built, message, type Shape, type Spec, type Unit } from "@/lib/ipc";
import { edit, say, useApp } from "@/lib/store";
import { INCH, MM, pair, show } from "@/lib/units";

const close = () => useApp.setState({ dialog: null });
const SHAPES: [Shape, string][] = [
  ["base", "Base cabinet"],
  ["wall", "Wall cabinet"],
  ["bookcase", "Bookcase"],
  ["drawer", "Drawer"],
];

function sizes(shape: Shape, unit: Unit) {
  const mm = {
    base: [600, 720, 560],
    wall: [600, 720, 320],
    bookcase: [900, 1900, 300],
    drawer: [500, 140, 500],
  };
  const inch = { base: [24, 34.5, 24], wall: [30, 30, 12], bookcase: [36, 72, 11.25], drawer: [20, 5.5, 20] };
  const [w, h, d] = (unit === "mm" ? mm : inch)[shape].map((n) => n * (unit === "mm" ? MM : INCH)) as [
    number,
    number,
    number,
  ];
  return {
    width: w,
    height: h,
    depth: d,
    shelves: { base: 1, wall: 2, bookcase: 4, drawer: 0 }[shape],
    doors: { base: 2, wall: 2, bookcase: 0, drawer: 0 }[shape],
    kick:
      shape === "base"
        ? unit === "mm"
          ? 100 * MM
          : 4 * INCH
        : shape === "bookcase"
          ? unit === "mm"
            ? 70 * MM
            : 3 * INCH
          : 0,
  };
}

/** Sizes in, parts out, with the piece drawn as it will stand. */
export function Template() {
  const job = useApp((s) => s.open?.job);
  const room = useApp((s) => s.room);
  const unit = job?.unit ?? "mm";
  const sheets = (room?.materials ?? []).filter((m) => m.kind === "sheet");
  const [s, setS] = useState<Spec>(() => {
    const last = sheets.find((m) => m.id === job?.parts.at(-1)?.materialId);
    const body =
      last && last.thickness >= 12 * MM ? last : (sheets.find((m) => m.thickness >= 15 * MM) ?? sheets[0]);
    const thin = [...sheets].sort((a, b) => a.thickness - b.thickness)[0];
    return {
      shape: "base",
      name: "Base cabinet",
      qty: 1,
      ...sizes("base", unit),
      materialId: body?.id ?? "",
      backId: thin?.id ?? "",
      frontId: body?.id ?? "",
      gap: unit === "mm" ? 3 * MM : INCH / 8,
      tapeId: room?.tapes[0]?.id ?? null,
    };
  });
  const [got, setGot] = useState<Built | null>(null);
  const [bad, setBad] = useState("");
  const [over, setOver] = useState<number | null>(null);
  useEffect(() => {
    let on = true;
    api.buildTemplate(s, unit).then(
      (x) => {
        if (!on) return;
        setGot(x);
        setBad("");
      },
      (e) => {
        if (!on) return;
        setGot(null);
        setBad(message(e));
      },
    );
    return () => {
      on = false;
    };
  }, [s, unit]);
  if (!job) return null;
  const set = (x: Partial<Spec>) => setS({ ...s, ...x });
  const options = sheets.map((m) => ({ value: m.id, label: m.name }));
  const drawer = s.shape === "drawer";
  const pieces = got?.parts.reduce((n, p) => n + p.qty, 0) ?? 0;
  const size = (label: string, k: "width" | "height" | "depth" | "kick" | "gap") => (
    <Field label={label}>
      <SizeInput value={s[k]} unit={unit} zero="0" onValue={(v) => set({ [k]: v })} />
    </Field>
  );
  return (
    <Modal
      title="Add a cabinet, shelf or drawer"
      width={940}
      onClose={close}
      footer={
        <>
          <span className="mr-auto text-red" role="alert">
            {bad}
          </span>
          <Button onClick={close}>Cancel</Button>
          <Button
            look="main"
            disabled={!got}
            onClick={() => {
              if (!got) return;
              edit((j) => ({ ...j, parts: [...j.parts, ...got.parts] }));
              close();
              useApp.setState({ tab: "parts" });
              say(`${s.name || "The piece"} added: ${count(pieces, "part")}`);
            }}
          >
            {got ? `Add ${count(pieces, "part")}` : "Add"}
          </Button>
        </>
      }
    >
      <div className="grid grid-cols-[312px_minmax(0,1fr)] gap-6">
        <div>
          <Pick
            label="Kind"
            value={s.shape}
            options={SHAPES.map(([value, label]) => ({ value, label }))}
            onValue={(v) => {
              const shape = v as Shape;
              const named = SHAPES.some(([, n]) => n === s.name);
              const name = SHAPES.find(([x]) => x === shape)?.[1] ?? "";
              set({ shape, ...sizes(shape, unit), ...(named ? { name } : {}) });
            }}
          />
          <div className="mt-3 grid grid-cols-[1fr_84px] gap-2">
            <Field label="Name">
              <TextInput value={s.name} maxLength={100} onValue={(name) => set({ name })} />
            </Field>
            <Field label="How many">
              <CountInput value={s.qty} min={1} max={100} onValue={(qty) => set({ qty })} />
            </Field>
          </div>
          <div className="mt-3 grid grid-cols-3 gap-2">
            {size("Width", "width")}
            {size("Height", "height")}
            {size("Depth", "depth")}
          </div>
          {!drawer && (
            <div className="mt-3 grid grid-cols-3 gap-2">
              <Field label="Shelves">
                <CountInput value={s.shelves} max={20} onValue={(shelves) => set({ shelves })} />
              </Field>
              <Field label="Doors">
                <CountInput value={s.doors} max={4} onValue={(doors) => set({ doors })} />
              </Field>
              {s.shape !== "wall" ? size("Toe kick", "kick") : s.doors > 0 && size("Door gap", "gap")}
            </div>
          )}
          <Field label={drawer ? "Sides, front and back" : "Body"} className="mt-3">
            <Pick
              label="Body"
              value={s.materialId}
              options={options}
              onValue={(materialId) => set({ materialId })}
            />
          </Field>
          <Field label={drawer ? "Bottom" : "Back"} className="mt-3">
            <Pick label="Back" value={s.backId} options={options} onValue={(backId) => set({ backId })} />
          </Field>
          {!drawer && s.doors > 0 && (
            <Field label="Doors" className="mt-3">
              <Pick
                label="Door material"
                value={s.frontId}
                options={options}
                onValue={(frontId) => set({ frontId })}
              />
            </Field>
          )}
          <Field label="Tape on the front edges" className="mt-3">
            <Pick
              label="Tape"
              value={s.tapeId ?? "none"}
              options={[
                { value: "none", label: "No tape" },
                ...(room?.tapes ?? []).map((t) => ({ value: t.id, label: t.name })),
              ]}
              onValue={(t) => set({ tapeId: t === "none" ? null : t })}
            />
          </Field>
        </div>
        <div className="flex min-w-0 flex-col">
          <div className="h-[300px] shrink-0 bg-film">
            {got && <Standing blocks={got.blocks} names={got.parts.map((p) => p.label)} over={over} />}
          </div>
          <div className="mt-2 max-h-[210px] overflow-y-auto">
            {got?.parts.map((p, i) => (
              // biome-ignore lint/a11y/noStaticElementInteractions: pointing only lights the part up in the drawing
              <div
                key={p.id}
                className={`grid min-h-[26px] grid-cols-[1fr_44px_150px] items-center border-rule border-b px-1 ${over === i ? "bg-chalk-wash" : ""}`}
                onMouseEnter={() => setOver(i)}
                onMouseLeave={() => setOver(null)}
              >
                <span className="truncate">{p.label}</span>
                <span className="text-right">{p.qty}</span>
                <span className="num text-right">{pair(p.length, p.width, unit)}</span>
              </div>
            ))}
          </div>
          {got && (
            <p className="mt-2 text-pencil text-sm">
              Sizes are finished sizes in {unit === "mm" ? "millimetres" : "inches"}, for butt joints. Outside{" "}
              <span className="num">
                {show(s.width, unit)} × {show(s.height, unit)} × {show(s.depth, unit)}
              </span>
              .
            </p>
          )}
        </div>
      </div>
    </Modal>
  );
}

/** The finished piece seen from the front right. Doors are drawn as glass, so the inside shows. */
function Standing({ blocks, names, over }: { blocks: Block[]; names: string[]; over: number | null }) {
  const view = useMemo(() => {
    const [cx, cy] = [0.46, 0.3];
    const at = (x: number, y: number, z: number) => [(x + z * cx) / 1e6, (-y - z * cy) / 1e6] as const;
    // From the back to the front, so that nearer boards cover farther ones.
    const sorted = [...blocks].sort((a, b) => b.z - a.z || a.x + a.w - (b.x + b.w) || a.y - b.y);
    const faces = sorted.map((b) => {
      const { x, y, z, w, h, d } = b;
      const poly = (...p: (readonly [number, number])[]) =>
        p.map((q) => q.map((n) => n.toFixed(1)).join(",")).join(" ");
      return {
        b,
        front: poly(at(x, y, z), at(x + w, y, z), at(x + w, y + h, z), at(x, y + h, z)),
        side: poly(at(x + w, y, z), at(x + w, y, z + d), at(x + w, y + h, z + d), at(x + w, y + h, z)),
        top: poly(at(x, y + h, z), at(x + w, y + h, z), at(x + w, y + h, z + d), at(x, y + h, z + d)),
      };
    });
    const X = Math.max(...blocks.map((b) => at(b.x + b.w, 0, b.z + b.d)[0]));
    const Y = Math.min(...blocks.map((b) => at(0, b.y + b.h, b.z + b.d)[1]));
    const m = Math.max(X, -Y) * 0.06;
    return { faces, box: `${-m} ${Y - m} ${X + 2 * m} ${-Y + 2 * m}`, line: Math.max(X, -Y) / 340 };
  }, [blocks]);
  return (
    <svg viewBox={view.box} className="size-full" role="img" aria-label="The finished piece">
      {view.faces.map(({ b, front, side, top }, i) => {
        const on = over === b.part;
        const door = /door/i.test(names[b.part] ?? "");
        const o = door && !on ? 0.28 : 1;
        const line = { stroke: "#54401f", strokeWidth: view.line, strokeLinejoin: "round" as const };
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: boards have no identity of their own
          <g key={i} opacity={door ? 0.92 : 1}>
            <polygon points={top} fill={on ? "#a5c6ea" : "#f0dcb6"} fillOpacity={o} {...line} />
            <polygon points={side} fill={on ? "#6f9fd3" : "#bd9863"} fillOpacity={o} {...line} />
            <polygon points={front} fill={on ? "#87b1e0" : "#dcbf8e"} fillOpacity={o} {...line} />
          </g>
        );
      })}
    </svg>
  );
}
