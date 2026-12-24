// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

/** The system Kerfline runs on, as its browser part names it. */
const agent = navigator.userAgent;
export const OS = /Windows/.test(agent) ? "windows" : /Mac/.test(agent) ? "macos" : "linux";

/** The main modifier: Cmd on macOS, Ctrl elsewhere. */
export const mod = (e: { ctrlKey: boolean; metaKey: boolean }) => (OS === "macos" ? e.metaKey : e.ctrlKey);

const MAC: [RegExp, string][] = [
  [/Ctrl\+Y/g, "⇧⌘Z"],
  [/Ctrl\+Del/g, "⌘⌫"],
  [/Ctrl\+/g, "⌘"],
];
/** Shortcuts are written for Windows and Linux; macOS gets its own signs. */
export const keyText = (t: string) => (OS === "macos" ? MAC.reduce((s, [a, b]) => s.replace(a, b), t) : t);
