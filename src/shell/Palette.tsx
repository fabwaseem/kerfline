// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Dialog } from "@base-ui/react/dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import { BACKDROP } from "@/components/ui/overlay";
import { count } from "@/lib/format";
import { api, type FileKind, type Theme } from "@/lib/ipc";
import { keyText, OS } from "@/lib/os";
import {
  act,
  boot,
  go,
  newJob,
  openJob,
  plan,
  saved,
  say,
  switchWorkspace,
  type Tab,
  ticked,
  useApp,
  view,
} from "@/lib/store";

type Cmd = { id: string; label: string; side?: string; words?: string; run: () => void };

export const exportAs = (kind: FileKind) => {
  const o = useApp.getState().open;
  if (o) void act(() => api.exportJob(o.id, kind), saved);
};

/** Every command, job and material from one field. */
export function Palette() {
  const rows = useApp((s) => s.rows);
  const room = useApp((s) => s.room);
  const sample = useApp((s) => s.boot?.prefs.sample ?? false);
  const screen = useApp((s) => s.screen);
  const hasPlan = useApp((s) => Boolean(s.open?.plan));
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const close = () => useApp.setState({ palette: false });

  const cmds = useMemo<Cmd[]>(() => {
    const theme = (t: Theme) => () =>
      void act(
        () => api.setTheme(t),
        () => void boot(),
      );
    const tab = (t: Tab) => () => useApp.setState({ tab: t });
    const show = useApp.setState;
    const job: Cmd[] =
      screen !== "job"
        ? []
        : [
            {
              id: "pl",
              label: "Plan cuts",
              side: "Ctrl+Enter",
              words: "optimise nest",
              run: () => void plan(6),
            },
            {
              id: "lh",
              label: "Look harder for a better plan",
              words: "optimise longer",
              run: () => void plan(30),
            },
            ...(hasPlan
              ? [
                  {
                    id: "ws",
                    label: "Workshop mode",
                    side: "F9",
                    words: "saw tick",
                    run: () => show({ workshop: true }),
                  },
                  {
                    id: "pr",
                    label: "Print or save a PDF",
                    side: "Ctrl+P",
                    run: () => show({ dialog: { kind: "print" } }),
                  },
                  {
                    id: "la",
                    label: "Print part labels",
                    words: "sticker",
                    run: () => show({ dialog: { kind: "print", first: "labels" } }),
                  },
                  {
                    id: "qu",
                    label: "Print the quote",
                    run: () => show({ dialog: { kind: "print", first: "quote" } }),
                  },
                  {
                    id: "cp",
                    label: "Compare plans side by side",
                    words: "aim waste cost sheets easy",
                    run: () => show({ tab: "plan", dialog: { kind: "compare" } }),
                  },
                  {
                    id: "wr",
                    label: "Something went wrong at the saw",
                    words: "rescue replan spoiled wrong cut mistake bench",
                    run: () => {
                      const o = useApp.getState().open;
                      if (o && ticked(o)) show({ workshop: true, rescue: "ask" });
                      else say("Nothing is cut yet. Tick a cut in the workshop first.");
                    },
                  },
                  {
                    id: "ph",
                    label: "Save a page for a phone at the saw",
                    words: "tablet mobile html workshop",
                    run: () => exportAs("workshop"),
                  },
                  { id: "ec", label: "Export the cut list as CSV", run: () => exportAs("cuts") },
                  { id: "es", label: "Export the shopping list as CSV", run: () => exportAs("shopping") },
                  {
                    id: "ed",
                    label: "Export the sheets as DXF",
                    words: "cad cnc",
                    run: () => exportAs("dxf"),
                  },
                ]
              : []),
            { id: "ep", label: "Export the parts as CSV", run: () => exportAs("parts") },
            {
              id: "te",
              label: "Add a cabinet, shelf or drawer",
              side: "Ctrl+T",
              words: "template",
              run: () => show({ dialog: { kind: "template" } }),
            },
            {
              id: "im",
              label: "Import parts from a CSV file",
              side: "Ctrl+I",
              run: () =>
                void act(api.chooseTable, (t) => t && show({ dialog: { kind: "import", table: t } })),
            },
            { id: "t1", label: "Go to Parts", side: "F6", run: tab("parts") },
            { id: "t2", label: "Go to Plan", side: "F7", run: tab("plan") },
            { id: "t3", label: "Go to Costs", side: "F8", run: tab("costs") },
          ];
    return [
      ...job,
      { id: "nj", label: "New job", side: "Ctrl+N", run: () => void newJob() },
      { id: "gj", label: "Go to Jobs", side: "Ctrl+1", run: () => void go("jobs") },
      {
        id: "gr",
        label: "Go to Stock room",
        side: "Ctrl+2",
        words: "materials offcuts tape",
        run: () => void go("room"),
      },
      { id: "gs", label: "Go to Settings", side: "Ctrl+,", run: () => void go("settings") },
      {
        id: "bk",
        label: "Back up everything",
        words: "export zip",
        run: () => void act(api.exportAll, saved),
      },
      { id: "tl", label: "Light appearance", words: "theme", run: theme("light") },
      { id: "td", label: "Dark appearance", words: "theme", run: theme("dark") },
      {
        id: "ts",
        label: OS === "windows" ? "Appearance as Windows" : "Appearance as the system",
        words: "theme system",
        run: theme("system"),
      },
      {
        id: "sw",
        label: sample ? "Go to my own workshop" : "Open the sample workshop",
        run: () => void switchWorkspace(!sample),
      },
      {
        id: "ks",
        label: "Keyboard shortcuts",
        side: "F1",
        run: () => show({ dialog: { kind: "shortcuts" } }),
      },
    ];
  }, [screen, hasPlan, sample]);

  const found = useMemo<Cmd[]>(() => {
    const terms = q.toLowerCase().split(/\s+/).filter(Boolean);
    const fits = (...t: string[]) => {
      const all = t.join(" ").toLowerCase();
      return terms.every((x) => all.includes(x));
    };
    const c = cmds.filter((x) => fits(x.label, x.words ?? ""));
    if (!terms.length) return c;
    const jobs = (rows ?? [])
      .filter((r) => fits(r.name, r.client))
      .slice(0, 12)
      .map((r) => ({
        id: r.id,
        label: r.name || "Untitled job",
        side: r.client || count(r.pieces, "part"),
        run: () => void openJob(r.id),
      }));
    const materials = (room?.materials ?? [])
      .filter((m) => fits(m.name))
      .slice(0, 8)
      .map((m) => ({
        id: m.id,
        label: m.name,
        side: "Material",
        run: () => {
          view.set("room", m.id);
          void go("room");
        },
      }));
    return [...c.slice(0, 7), ...jobs, ...materials];
  }, [q, cmds, rows, room]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new search starts at the top
  useEffect(() => setAt(0), [q]);
  useEffect(() => {
    list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  }, [at]);
  const run = (c: Cmd | undefined) => {
    if (!c) return;
    close();
    c.run();
  };
  return (
    <Dialog.Root open onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Backdrop className={BACKDROP} />
        <Dialog.Popup
          aria-label="Find or do"
          className="popup fixed top-[72px] left-1/2 z-40 w-[580px] max-w-[calc(100vw-40px)] !transition-none [transform:translateX(-50%)]"
        >
          <input
            role="combobox"
            aria-expanded
            aria-controls="found"
            aria-activedescendant={found[at] ? `cmd-${found[at].id}` : undefined}
            aria-label="Find or do"
            className="h-[44px] w-full border-rule border-b bg-transparent px-4 text-lg outline-none"
            placeholder="Find a job, a material or a command"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") setAt((i) => (i + 1) % Math.max(1, found.length));
              else if (e.key === "ArrowUp") setAt((i) => (i - 1 + found.length) % Math.max(1, found.length));
              else if (e.key === "Enter") run(found[at]);
              else return;
              e.preventDefault();
            }}
          />
          <div
            ref={list}
            id="found"
            role="listbox"
            aria-label="Results"
            className="max-h-[min(430px,60vh)] overflow-y-auto py-1"
          >
            {found.map((c, i) => (
              // biome-ignore lint/a11y/useFocusableInteractive: focus stays in the field
              // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled on the field
              <div
                key={c.id}
                id={`cmd-${c.id}`}
                role="option"
                aria-selected={i === at}
                className="option !px-4 hover:!bg-transparent aria-selected:!bg-chalk-wash"
                onMouseMove={() => i !== at && setAt(i)}
                onClick={() => run(c)}
              >
                <span className="min-w-0 grow truncate">{c.label}</span>
                <span className="max-w-[45%] shrink-0 truncate text-pencil text-sm">
                  {keyText(c.side ?? "")}
                </span>
              </div>
            ))}
            {found.length === 0 && <p className="px-4 py-3 text-pencil">Nothing found for “{q}”.</p>}
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
