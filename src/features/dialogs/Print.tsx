// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { FolderOpen, Printer as PrinterIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { Button, Check, Field, Seg } from "@/components/ui/basics";
import { CountInput, Pick } from "@/components/ui/inputs";
import { Modal } from "@/components/ui/overlay";
import { count } from "@/lib/format";
import { api, message, type Preview, type Printer, pageUrl, type Print as What } from "@/lib/ipc";
import { OS } from "@/lib/os";
import { act, boot, saved, say, useApp, view } from "@/lib/store";

type Kind = "pages" | "labels";
type First = "diagrams" | "labels" | "quote" | "shopping";
const close = () => useApp.setState({ dialog: null });

export function Print({ first }: { first: First }) {
  const b = useApp((s) => s.boot);
  const open = useApp((s) => s.open);
  const [kind, setKind] = useState<Kind>(first === "labels" ? "labels" : "pages");
  const [what, setWhat] = useState<What>({
    paper: b?.setup.paper ?? "a4",
    diagrams: first === "diagrams" || first === "labels",
    cutList: first === "diagrams" || first === "labels",
    quote: first === "quote",
    shopping: first === "shopping",
    labels: null,
    skip: 0,
  });
  const [label, setLabel] = useState(b?.setup.label || b?.labels[0]?.id || "");
  const [skip, setSkip] = useState(0);
  const [p, setP] = useState<Preview | null>(null);
  const [bad, setBad] = useState("");
  const [printers, setPrinters] = useState<Printer[] | null>(null);
  const [printer, setPrinter] = useState("");
  const [copies, setCopies] = useState(1);
  const [busy, setBusy] = useState(false);
  const id = open?.id ?? "";
  const nothing = kind === "pages" && !what.diagrams && !what.cutList && !what.quote && !what.shopping;

  useEffect(() => {
    if (OS === "windows")
      api.printers().then(
        (l) => {
          setPrinters(l);
          const last = view.get("printer");
          setPrinter((l.find((x) => x.name === last) ?? l.find((x) => x.default) ?? l[0])?.name ?? "");
        },
        () => setPrinters([]),
      );
  }, []);
  useEffect(() => {
    if (nothing) return setP(null);
    let on = true;
    const w: What =
      kind === "labels"
        ? { ...what, diagrams: false, cutList: false, quote: false, shopping: false, labels: label, skip }
        : { ...what, labels: null, skip: 0 };
    api.preview(id, w).then(
      (x) => {
        if (!on) return;
        setP(x as Preview);
        setBad("");
      },
      (e) => on && setBad(message(e)),
    );
    return () => {
      on = false;
    };
  }, [id, kind, what, label, skip, nothing]);

  if (!open || !b) return null;
  const name = `${open.job.name || "Job"} ${kind === "labels" ? "labels" : what.quote && !what.diagrams ? "quote" : what.shopping && !what.diagrams ? "shopping list" : "cutting plan"}`;
  const sheet = b.labels.find((l) => l.id === label);
  const per = (sheet?.cols ?? 1) * (sheet?.rows ?? 1);
  const print = async () => {
    if (!p) return;
    setBusy(true);
    if (OS !== "windows") {
      await act(() => api.openPdf(p.token, name), close);
      return setBusy(false);
    }
    view.set("printer", printer);
    await act(
      () => api.printPages(p.token, name, printer, copies),
      () => {
        close();
        say(`${count(p.pages.length, "page")} sent to ${printer}`);
      },
    );
    setBusy(false);
  };
  return (
    <Modal
      title="Print"
      width={980}
      tall
      onClose={close}
      footer={
        <>
          <span className="mr-auto text-pencil" aria-live="polite">
            {p && !nothing ? count(p.pages.length, "page") : ""}
          </span>
          <Button
            icon={FolderOpen}
            disabled={!p || nothing}
            onClick={() => p && void act(() => api.savePdf(p.token, name), saved)}
          >
            Save as PDF
          </Button>
          <Button
            look="main"
            icon={PrinterIcon}
            disabled={!p || nothing || (OS === "windows" && !printer)}
            busy={busy}
            onClick={() => void print()}
          >
            {OS === "windows" ? "Print" : "Open to print"}
          </Button>
        </>
      }
    >
      <div className="grid h-full grid-cols-[232px_1fr] gap-6">
        <div>
          <Seg
            label="What to print"
            value={kind}
            onChange={setKind}
            options={[
              ["pages", "Pages"],
              ["labels", "Part labels"],
            ]}
          />
          {kind === "pages" ? (
            <div className="mt-3">
              <Check checked={what.diagrams} onChange={(diagrams) => setWhat({ ...what, diagrams })}>
                Cutting diagrams
              </Check>
              <Check checked={what.cutList} onChange={(cutList) => setWhat({ ...what, cutList })}>
                Parts list
              </Check>
              <Check checked={what.quote} onChange={(quote) => setWhat({ ...what, quote })}>
                Quote
              </Check>
              <Check checked={what.shopping} onChange={(shopping) => setWhat({ ...what, shopping })}>
                Shopping list
              </Check>
              <div className="mt-3">
                <span className="mb-1 block text-pencil text-sm">Paper</span>
                <Seg
                  label="Paper"
                  value={what.paper}
                  onChange={(paper) => setWhat({ ...what, paper })}
                  options={[
                    ["a4", "A4"],
                    ["letter", "Letter"],
                  ]}
                />
              </div>
            </div>
          ) : (
            <div className="mt-3">
              <Field label="Labels">
                <Pick
                  label="Labels"
                  value={label}
                  options={b.labels.map((l) => ({ value: l.id, label: l.name }))}
                  onValue={(v) => {
                    setLabel(v);
                    setSkip(0);
                    void act(
                      () => api.saveSetup({ ...b.setup, label: v }),
                      () => void boot(),
                    );
                  }}
                />
              </Field>
              {per > 1 && (
                <Field label="Labels already used on the first sheet" className="mt-3">
                  <CountInput value={skip} max={per - 1} onValue={setSkip} />
                </Field>
              )}
              <p className="mt-3 text-pencil">
                One label for each part, with its size, cabinet, taped edges and the sheet it comes from.
                Print at 100%.
              </p>
            </div>
          )}
          <div className="mt-5 border-rule border-t pt-4">
            {OS === "windows" ? (
              <>
                <Field
                  label="Printer"
                  error={printers?.length === 0 ? "Windows has no printer set up. Save a PDF instead." : null}
                >
                  <Pick
                    label="Printer"
                    value={printer}
                    options={(printers ?? []).map((x) => ({ value: x.name, label: x.name }))}
                    onValue={setPrinter}
                    disabled={!printers?.length}
                  />
                </Field>
                <Field label="Copies" className="mt-3 w-[80px]">
                  <CountInput value={copies} min={1} max={99} onValue={setCopies} />
                </Field>
              </>
            ) : (
              <p className="text-pencil">
                The pages open as a PDF in your usual viewer. Print them from there at 100%.
              </p>
            )}
          </div>
        </div>
        <section
          aria-label="Pages"
          // biome-ignore lint/a11y/noNoninteractiveTabindex: the pages are scrolled with the arrow keys
          tabIndex={0}
          className="min-h-0 overflow-y-auto border border-rule bg-film-deep p-4"
        >
          {bad ? (
            <p role="alert" className="text-red">
              {bad}
            </p>
          ) : nothing ? (
            <p className="text-pencil">Tick what you want on paper.</p>
          ) : !p ? (
            <div role="status" aria-label="Loading" className="bone mx-auto aspect-[1.414] w-full" />
          ) : (
            p.pages.slice(0, 60).map(([w, h], i) => (
              <img
                // biome-ignore lint/suspicious/noArrayIndexKey: pages are known by their number
                key={`${p.token}/${i}`}
                loading="lazy"
                src={pageUrl(p.token, i, Math.min(3, (window.devicePixelRatio || 1) * 1.3))}
                alt={`Page ${i + 1} of ${p.pages.length}`}
                style={{ aspectRatio: `${w}/${h}`, maxWidth: w * 1.3 }}
                className="mx-auto mb-4 block w-full bg-[#fff] shadow-[0_1px_5px_rgb(var(--shade)/0.3)]"
              />
            ))
          )}
          {p && p.pages.length > 60 && <p className="text-pencil">and {p.pages.length - 60} more pages</p>}
        </section>
      </div>
    </Modal>
  );
}
