// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useState } from "react";
import { Button, Check, Field, Seg } from "@/components/ui/basics";
import { Pick } from "@/components/ui/inputs";
import { Modal } from "@/components/ui/overlay";
import { count } from "@/lib/format";
import { api, type Field as Col, type Imported, message, type Table, type Unit } from "@/lib/ipc";
import { edit, say, useApp } from "@/lib/store";
import { show } from "@/lib/units";

const COLS: { value: Col; label: string }[] = [
  { value: "skip", label: "Leave out" },
  { value: "label", label: "Part name" },
  { value: "qty", label: "Quantity" },
  { value: "length", label: "Length" },
  { value: "width", label: "Width" },
  { value: "material", label: "Material" },
  { value: "grain", label: "Grain" },
  { value: "group", label: "Cabinet" },
  { value: "note", label: "Note" },
  { value: "l1", label: "Tape, long side 1" },
  { value: "l2", label: "Tape, long side 2" },
  { value: "w1", label: "Tape, short side 1" },
  { value: "w2", label: "Tape, short side 2" },
];
const close = () => useApp.setState({ dialog: null });

/** Rows from a spreadsheet, with the meaning of each column open to correction. */
export function Import({ first }: { first: Table }) {
  const job = useApp((s) => s.open?.job);
  const materials = useApp((s) => s.room?.materials) ?? [];
  const [t, setT] = useState(first);
  const [unit, setUnit] = useState<Unit>(first.unit ?? job?.unit ?? "mm");
  const [material, setMaterial] = useState(job?.parts.at(-1)?.materialId || materials[0]?.id || "");
  const [got, setGot] = useState<Imported | null>(null);
  const [bad, setBad] = useState("");
  useEffect(() => {
    let on = true;
    api.tableParts(t, unit, material).then(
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
  }, [t, unit, material]);
  if (!job) return null;
  const width = Math.max(...t.rows.map((r) => r.length), 1);
  const body = t.header ? t.rows.slice(1) : t.rows;
  const head = t.header ? t.rows[0] : undefined;
  const n = got?.parts.length ?? 0;
  const wrong = new Set(got?.problems.map((p) => p.row));
  const add = () => {
    if (!got) return;
    edit((j) => ({ ...j, parts: [...j.parts, ...got.parts] }));
    close();
    useApp.setState({ tab: "parts" });
    say(`${count(n, "line")} added${got.problems.length ? `, ${got.problems.length} left out` : ""}`);
  };
  return (
    <Modal
      title="Import parts"
      width={900}
      tall
      onClose={close}
      footer={
        <>
          <span className="mr-auto" aria-live="polite">
            {bad ? (
              <span className="text-red">{bad}</span>
            ) : got ? (
              <>
                {count(n, "line")} ready
                {n > 0 && (
                  <span className="text-pencil">
                    , for example <span className="num">{show(got.parts[0]?.length ?? 0, job.unit)}</span>
                    {got.parts[0]?.width ? (
                      <>
                        {" × "}
                        <span className="num">{show(got.parts[0].width, job.unit)}</span>
                      </>
                    ) : null}{" "}
                    {job.unit}
                  </span>
                )}
              </>
            ) : null}
          </span>
          <Button onClick={close}>Cancel</Button>
          <Button look="main" disabled={!n} onClick={add}>
            {n ? `Add ${count(n, "line")}` : "Add"}
          </Button>
        </>
      }
    >
      <div className="flex flex-wrap items-end gap-x-6 gap-y-3 pb-3">
        <div>
          <span className="mb-1 block text-pencil text-sm">Sizes without a unit are in</span>
          <Seg
            label="Sizes are in"
            value={unit}
            onChange={setUnit}
            options={[
              ["mm", "Millimetres"],
              ["in", "Inches"],
            ]}
          />
        </div>
        <Field label="Material where none is named" className="w-[240px]">
          <Pick
            label="Material where none is named"
            value={material}
            options={materials.map((m) => ({ value: m.id, label: m.name }))}
            onValue={setMaterial}
          />
        </Field>
        <Check checked={t.header} onChange={(header) => setT({ ...t, header })}>
          First row names the columns
        </Check>
      </div>
      {got && got.problems.length > 0 && (
        <div role="alert" className="mb-3 max-h-[92px] overflow-y-auto bg-red-wash px-3 py-2 text-red">
          {got.problems.slice(0, 40).map((p) => (
            <p key={p.row}>
              Row {p.row}: {p.text}
            </p>
          ))}
          {got.problems.length > 40 && <p>and {got.problems.length - 40} more rows</p>}
        </div>
      )}
      <div className="overflow-x-auto border border-rule">
        <table className="w-full border-collapse text-left">
          <thead>
            <tr>
              <th className="w-[40px]">
                <span className="sr-only">Line</span>
              </th>
              {Array.from({ length: width }, (_, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: columns are known by their place
                <th key={i} className="min-w-[124px] border-rule border-l p-1 align-top font-normal">
                  <Pick
                    label={`Column ${i + 1}`}
                    value={t.fields[i] ?? "skip"}
                    options={COLS}
                    onValue={(v) => {
                      const f = Array.from({ length: width }, (_, k) => t.fields[k] ?? "skip");
                      // A meaning belongs to one column.
                      setT({ ...t, fields: f.map((x, k) => (k === i ? (v as Col) : x === v ? "skip" : x)) });
                    }}
                  />
                  {head && (
                    <span className="block truncate px-1 pt-1 text-pencil text-sm" title={head[i]}>
                      {head[i]}
                    </span>
                  )}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {body.slice(0, 100).map((r, y) => {
              const row = y + (t.header ? 2 : 1);
              return (
                <tr key={row} className={`border-rule border-t ${wrong.has(row) ? "bg-red-wash" : ""}`}>
                  <td className="px-2 text-right text-pencil text-sm">{row}</td>
                  {Array.from({ length: width }, (_, i) => (
                    <td
                      // biome-ignore lint/suspicious/noArrayIndexKey: columns are known by their place
                      key={i}
                      className={`max-w-[220px] truncate border-rule border-l px-2 py-1 ${(t.fields[i] ?? "skip") === "skip" ? "text-pencil opacity-60" : ""}`}
                      title={r[i]}
                    >
                      {r[i]}
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {body.length > 100 && <p className="pt-2 text-pencil">and {body.length - 100} more rows</p>}
    </Modal>
  );
}
