// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FileInput } from "lucide-react";
import { useEffect, useState } from "react";
import { Blank, Button } from "@/components/ui/basics";
import { JobPage, JobStatus } from "@/features/job/JobPage";
import { Jobs } from "@/features/jobs/Jobs";
import { StockRoom } from "@/features/room/StockRoom";
import { Settings } from "@/features/settings/Settings";
import { Welcome } from "@/features/welcome/Welcome";
import { Workshop } from "@/features/workshop/Workshop";
import { api, type Theme } from "@/lib/ipc";
import { mod } from "@/lib/os";
import {
  act,
  backToJob,
  boot,
  flush,
  go,
  loadRoom,
  loadRows,
  newJob,
  plan,
  redo,
  undo,
  useApp,
} from "@/lib/store";
import { Dialogs } from "./Dialogs";
import { MessageStrip } from "./MessageStrip";
import { Palette } from "./Palette";
import { TitleBar } from "./TitleBar";

export function App() {
  const b = useApp((s) => s.boot);
  const broken = useApp((s) => s.broken);
  const palette = useApp((s) => s.palette);
  const screen = useApp((s) => s.screen);
  const workshop = useApp((s) => s.workshop);
  const hasJob = useApp((s) => s.open !== null);
  const ready = b !== null && (b.setup.ready || b.prefs.sample);
  useTheme(b?.prefs.theme);
  useKeys(ready);
  useClosing();
  const over = useDrops(ready);

  useEffect(() => {
    void boot().then(async () => {
      const now = useApp.getState().boot;
      if (now?.setup.ready || now?.prefs.sample) await Promise.all([loadRows(), loadRoom()]);
    });
  }, []);
  useEffect(() => {
    if (b || broken) void getCurrentWindow().show();
  }, [b, broken]);

  return (
    <div className="flex h-full flex-col">
      <TitleBar ready={ready} />
      <div className="flex min-h-0 grow flex-col">
        {broken ? (
          <Blank
            title="Kerfline could not open its data"
            action={<Button onClick={() => void boot()}>Try again</Button>}
          >
            {broken}
          </Blank>
        ) : !b ? null : !ready ? (
          <Welcome />
        ) : workshop && screen === "job" ? (
          <Workshop />
        ) : screen === "job" && hasJob ? (
          <JobPage />
        ) : (
          <>
            <div className="ply-edge" />
            <main className="min-h-0 grow">
              {screen === "jobs" ? <Jobs /> : screen === "room" ? <StockRoom /> : <Settings />}
            </main>
          </>
        )}
      </div>
      {ready && !workshop && (
        <MessageStrip>
          {screen === "job" ? (
            <JobStatus />
          ) : hasJob ? (
            <button
              type="button"
              className="text-chalk underline underline-offset-2"
              onClick={() => void backToJob()}
            >
              Back to {useApp.getState().open?.job.name || "the open job"}
            </button>
          ) : (
            <span className="text-sm">Everything is kept on this computer.</span>
          )}
        </MessageStrip>
      )}
      {(!ready || workshop) && b && <MessageStrip>{null}</MessageStrip>}
      {palette && ready && <Palette />}
      <Dialogs />
      {over && (
        <div className="pointer-events-none fixed inset-3 top-[44px] z-50 flex items-center justify-center border-2 border-chalk border-dashed bg-sheet/92">
          <p className="flex items-center gap-3 text-xl">
            <FileInput size={22} strokeWidth={1.5} aria-hidden /> Drop to import this parts list
          </p>
        </div>
      )}
    </div>
  );
}

function useTheme(theme: Theme | undefined) {
  useEffect(() => {
    const dark = matchMedia("(prefers-color-scheme: dark)");
    const set = () => {
      const on = theme === "dark" || (theme !== "light" && dark.matches);
      document.documentElement.dataset.theme = on ? "dark" : "light";
    };
    set();
    dark.addEventListener("change", set);
    return () => dark.removeEventListener("change", set);
  }, [theme]);
}

const typing = (t: EventTarget | null) =>
  t instanceof HTMLElement && t.matches("input:not([type=checkbox]):not([type=range]),textarea");

function useKeys(ready: boolean) {
  useEffect(() => {
    if (!ready) return;
    const k = (e: KeyboardEvent) => {
      const s = useApp.getState();
      const key = e.key.toLowerCase();
      const ctrl = mod(e) && !e.altKey;
      const job = s.screen === "job" && s.open;
      if (ctrl && key === "k") !s.dialog && !s.workshop && useApp.setState({ palette: !s.palette });
      else if (e.key === "F5" || (ctrl && key === "r")) {
        // A browser reload would drop the place.
      } else if (s.dialog || s.palette || s.workshop) return;
      else if (e.key === "F1") useApp.setState({ dialog: { kind: "shortcuts" } });
      else if (ctrl && key === "n") void newJob();
      else if (ctrl && e.key === ",") void go("settings");
      else if (ctrl && key === "1") void go("jobs");
      else if (ctrl && key === "2") void go("room");
      else if (job && ctrl && key === "enter") void plan(6);
      else if (job && ctrl && key === "p") useApp.setState({ dialog: { kind: "print" } });
      else if (job && ctrl && key === "t") useApp.setState({ dialog: { kind: "template" } });
      else if (job && ctrl && key === "i") {
        void act(api.chooseTable, (t) => t && useApp.setState({ dialog: { kind: "import", table: t } }));
      } else if (job && e.key === "F6") useApp.setState({ tab: "parts" });
      else if (job && e.key === "F7") useApp.setState({ tab: "plan" });
      else if (job && e.key === "F8") useApp.setState({ tab: "costs" });
      else if (job && e.key === "F9" && s.open?.plan) useApp.setState({ workshop: true });
      else if (job && ctrl && (key === "z" || key === "y")) {
        // A field that is being typed in keeps its own undo until it is left.
        const f = e.target instanceof HTMLInputElement ? e.target : null;
        if (f && f.dataset.dirty === "true") return;
        if (key === "y" || e.shiftKey) redo();
        else undo();
      } else if ((ctrl && key === "f") || (e.key === "/" && !typing(e.target))) {
        const f = document.querySelector<HTMLInputElement>("[data-find]");
        if (f) f.focus();
        else if (!ctrl) return;
      } else return;
      e.preventDefault();
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, [ready]);
  useEffect(() => {
    // The browser's own menu has nothing to offer outside text fields.
    const m = (e: MouseEvent) => {
      if (!(e.target instanceof HTMLElement && e.target.closest("input,textarea,[data-copy]")))
        e.preventDefault();
    };
    addEventListener("contextmenu", m);
    return () => removeEventListener("contextmenu", m);
  }, []);
}

function useClosing() {
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested(async () => {
      (document.activeElement as HTMLElement | null)?.blur();
      await flush();
    });
    return () => void off.then((f) => f());
  }, []);
}

/** A parts list dropped anywhere on the window. */
function useDrops(ready: boolean) {
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (!ready) return;
    const off = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === "enter") setOver(true);
      else if (p.type === "leave") setOver(false);
      else if (p.type === "drop") {
        setOver(false);
        const path = p.paths[0];
        if (!path) return;
        void act(async () => {
          const table = await api.dropTable(path);
          const s = useApp.getState();
          if (s.screen !== "job" || !s.open || s.open.cutAt) await newJob(nameOf(path));
          useApp.setState({ dialog: { kind: "import", table } });
        });
      }
    });
    return () => void off.then((f) => f());
  }, [ready]);
  return over;
}
const nameOf = (path: string) => (path.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "");
