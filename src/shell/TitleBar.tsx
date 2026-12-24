// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { getCurrentWindow } from "@tauri-apps/api/window";
import { Search } from "lucide-react";
import { useEffect, useState } from "react";
import { keyText, OS } from "@/lib/os";
import { go, type Screen, switchWorkspace, useApp } from "@/lib/store";

const win = getCurrentWindow();
const BUTTON = "flex h-[36px] w-[44px] items-center justify-center";
const PLACES: [Exclude<Screen, "job">, string][] = [
  ["jobs", "Jobs"],
  ["room", "Stock room"],
  ["settings", "Settings"],
];

/** Drawn title bar. The maximise button lies under a native area that offers snap layouts. */
export function TitleBar({ ready }: { ready: boolean }) {
  const screen = useApp((s) => s.screen);
  const sample = useApp((s) => s.boot?.prefs.sample ?? false);
  const [max, setMax] = useState(false);
  const [over, setOver] = useState(false);
  useEffect(() => {
    const read = () => void win.isMaximized().then(setMax);
    read();
    const a = win.onResized(read);
    const b = win.listen<boolean>("maximise-hover", (e) => setOver(e.payload));
    return () => {
      void a.then((f) => f());
      void b.then((f) => f());
    };
  }, []);
  return (
    <header data-tauri-drag-region className="on-ply flex h-[36px] shrink-0 items-center bg-ply text-ply-ink">
      <img
        src="/icon.svg"
        alt=""
        className={`pointer-events-none size-[18px] shrink-0 ${OS === "macos" ? "ml-[78px]" : "ml-3"}`}
      />
      <span className="pointer-events-none mr-4 ml-2 font-bold text-[14px]">Kerfline</span>
      {ready && (
        <nav aria-label="Main" className="flex h-full">
          {PLACES.map(([s, label]) => {
            const on = screen === s || (s === "jobs" && screen === "job");
            return (
              <button
                key={s}
                type="button"
                aria-current={on ? "page" : undefined}
                className={`relative h-full px-3 hover:bg-ply-deep ${on ? "font-semibold" : "text-ply-soft"}`}
                onClick={() => void go(s)}
              >
                {label}
              </button>
            );
          })}
        </nav>
      )}
      {sample && (
        <span className="ml-4 flex min-w-0 items-center gap-2 text-sm">
          <span className="truncate">Sample workshop</span>
          <button
            type="button"
            className="shrink-0 underline underline-offset-2 hover:no-underline"
            onClick={() => void switchWorkspace(false)}
          >
            Go to mine
          </button>
        </span>
      )}
      <span className="pointer-events-none ml-auto" />
      {ready && (
        <button
          type="button"
          className="mr-3 flex h-[26px] w-[220px] shrink-0 items-center gap-2 rounded-sm border border-ply-line px-2.5 text-ply-soft text-sm hover:bg-ply-deep hover:text-ply-ink"
          onClick={() => useApp.setState({ palette: true })}
        >
          <Search size={13} aria-hidden />
          Find or do
          <kbd className="ml-auto font-sans text-xs">{keyText("Ctrl+K")}</kbd>
        </button>
      )}
      {OS !== "macos" && <WindowButtons max={max} over={over} />}
    </header>
  );
}

/** macOS draws its own, for which the bar leaves room on the left. */
function WindowButtons({ max, over }: { max: boolean; over: boolean }) {
  return (
    <>
      <button
        type="button"
        tabIndex={-1}
        aria-label="Minimise"
        className={`${BUTTON} hover:bg-ply-deep`}
        onClick={() => void win.minimize()}
      >
        <svg width="10" height="10" aria-hidden>
          <path d="M0 5.5h10" stroke="currentColor" />
        </svg>
      </button>
      <button
        type="button"
        tabIndex={-1}
        aria-label={max ? "Restore" : "Maximise"}
        className={`${BUTTON} hover:bg-ply-deep ${over ? "bg-ply-deep" : ""}`}
        onClick={() => void win.toggleMaximize()}
      >
        <svg width="10" height="10" fill="none" stroke="currentColor" aria-hidden>
          {max ? <path d="M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" /> : <path d="M.5.5h9v9h-9z" />}
        </svg>
      </button>
      <button
        type="button"
        tabIndex={-1}
        aria-label="Close"
        className={`${BUTTON} hover:bg-[#b3261e] hover:text-[#fff]`}
        onClick={() => void win.close()}
      >
        <svg width="10" height="10" stroke="currentColor" aria-hidden>
          <path d="M0 0l10 10M10 0L0 10" />
        </svg>
      </button>
    </>
  );
}
