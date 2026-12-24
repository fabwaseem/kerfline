// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import {
  api,
  type Boot,
  code,
  type Job,
  message,
  type Objective,
  type Opened,
  type Part,
  type Rescue,
  type Room,
  type Row,
  type Table,
} from "./ipc";

export type Screen = "jobs" | "room" | "settings" | "job";
export type Tab = "parts" | "plan" | "costs";

/** Things that open over the page. */
export type Dialog =
  | { kind: "import"; table: Table }
  | { kind: "template" }
  | { kind: "print"; first?: "diagrams" | "labels" | "quote" | "shopping" }
  | { kind: "compare" }
  | { kind: "shortcuts" }
  | { kind: "ask"; title: string; text: string; yes: string; danger?: boolean; run: () => void };

export type Note = { id: number; text: string; bad?: boolean; action?: { label: string; run: () => void } };
export type Planning = { share: number; material: string; sheets: number; long: boolean };
export type Pick = { material: number; sheet: number };

type State = {
  boot: Boot | null;
  broken: string | null;
  rows: Row[] | null;
  room: Room | null;
  screen: Screen;
  tab: Tab;
  open: Opened | null;
  /** Counts edits, so that a plan of older parts is not taken for a new one. */
  version: number;
  past: { job: Job; key: string }[];
  future: Job[];
  planning: Planning | null;
  /** Why there is no plan, in a sentence for the user. */
  halted: string | null;
  saving: boolean;
  pick: Pick;
  workshop: boolean;
  /** In the workshop: something went wrong, or the rest is planned again. */
  rescue: "ask" | "rest" | null;
  palette: boolean;
  dialog: Dialog | null;
  notes: Note[];
};

export const useApp = create<State>(() => ({
  boot: null,
  broken: null,
  rows: null,
  room: null,
  screen: "jobs",
  tab: "parts",
  open: null,
  version: 0,
  past: [],
  future: [],
  planning: null,
  halted: null,
  saving: false,
  pick: { material: 0, sheet: 0 },
  workshop: false,
  rescue: null,
  palette: false,
  dialog: null,
  notes: [],
}));
const set = useApp.setState;
const get = useApp.getState;
// Leaving the workshop, by whatever way, ends what was asked there.
useApp.subscribe((s) => !s.workshop && s.rescue && set({ rescue: null }));

// ---- messages --------------------------------------------------------------

let nextNote = 1;
function note(n: Omit<Note, "id">) {
  const id = nextNote++;
  set((s) => ({ notes: [...s.notes.filter((x) => x.text !== n.text), { ...n, id }].slice(-3) }));
  setTimeout(() => dropNote(id), n.bad ? 12_000 : n.action ? 9_000 : 4_500);
}
export const say = (text: string, action?: Note["action"]) => note({ text, action });
export const warn = (e: unknown) => note({ text: message(e), bad: true });
/** What was wrong has been put right. */
export const settle = () => {
  if (get().notes.some((n) => n.bad)) set((s) => ({ notes: s.notes.filter((n) => !n.bad) }));
};
export const dropNote = (id: number) => set((s) => ({ notes: s.notes.filter((n) => n.id !== id) }));

/** Run a change and show what went wrong if it did. */
export async function act<T>(job: () => Promise<T>, done?: (v: T) => void): Promise<T | undefined> {
  try {
    const v = await job();
    done?.(v);
    return v;
  } catch (e) {
    if (code(e) !== "stopped") warn(e);
    return undefined;
  }
}
/** Say where a file went, with a way to it. */
export const saved = (path: string | null) => {
  if (path) say(`Saved as ${path}`, { label: "Show in folder", run: () => void act(() => api.reveal(path)) });
};

// ---- loading ---------------------------------------------------------------

export async function boot() {
  try {
    set({ boot: await api.boot(), broken: null });
  } catch (e) {
    set({ broken: message(e) });
  }
}
export const loadRows = () => act(api.jobs, (rows) => set({ rows }));
export const loadRoom = () => act(api.room, (room) => set({ room }));

export const view = {
  get: (key: string) => get().boot?.prefs.view[key],
  set: (key: string, value: string) => {
    const b = get().boot;
    if (!b || b.prefs.view[key] === value) return;
    b.prefs.view[key] = value;
    void api.setView(key, value).catch(() => {});
  },
};

export async function openJob(id: string, tab?: Tab) {
  await flush();
  await loadRoom();
  await act(
    () => api.job(id),
    (open) => {
      const first = open.plan && open.job.parts.length ? "plan" : "parts";
      set({
        open,
        screen: "job",
        tab: tab ?? first,
        past: [],
        future: [],
        halted: null,
        ...cancel(),
        pick: { material: 0, sheet: 0 },
        version: get().version + 1,
      });
      view.set("job", id);
      if (!open.plan) maybePlan();
    },
  );
}

export async function go(screen: Exclude<Screen, "job">) {
  await flush();
  set({ screen, workshop: false, ...cancel() });
  if (screen === "jobs") {
    set({ open: null });
    void loadRows();
  }
  if (screen === "room") void loadRoom();
}

/** Back from the stock room or settings to the job that is still open. */
export async function backToJob() {
  const id = get().open?.id;
  if (!id) return go("jobs");
  await loadRoom();
  await act(
    () => api.job(id),
    (open) => {
      set({ open, screen: "job" });
      if (!open.fits) maybePlan();
    },
  );
}

// ---- editing a job ---------------------------------------------------------

let saveTimer: ReturnType<typeof setTimeout> | undefined;
let planTimer: ReturnType<typeof setTimeout> | undefined;

/** Change the job. Edits with the same `key` in a row count as one step for undo. */
export function edit(change: (j: Job) => Job, key = "") {
  const { open, past } = get();
  if (!open || open.cutAt) return;
  const job = change(open.job);
  if (job === open.job) return;
  const last = past.at(-1);
  const same = key !== "" && last?.key === key;
  put(job, same ? past : [...past, { job: open.job, key }].slice(-200), []);
}

function put(job: Job, past: State["past"], future: Job[]) {
  const { open, version } = get();
  if (!open) return;
  set({
    open: { ...open, job, fits: false },
    past,
    future,
    version: version + 1,
    saving: true,
    halted: null,
    ...cancel(),
  });
  clearTimeout(planTimer);
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => void flush(), 250);
}

export function undo() {
  const { open, past, future } = get();
  const last = past.at(-1);
  if (open && last && !open.cutAt) put(last.job, past.slice(0, -1), [open.job, ...future]);
}
export function redo() {
  const { open, past, future } = get();
  const [next, ...rest] = future;
  if (open && next && !open.cutAt) put(next, [...past, { job: open.job, key: "" }], rest);
}

export const editPart = (id: string, change: Partial<Part>, key = "") =>
  edit(
    (j) => ({ ...j, parts: j.parts.map((p) => (p.id === id ? { ...p, ...change } : p)) }),
    key && `${id}.${key}`,
  );

/** Write what is not saved yet. */
export async function flush() {
  clearTimeout(saveTimer);
  const { open, version, saving } = get();
  if (!open || !saving) return;
  try {
    const fits = await api.saveJob(open.id, open.job);
    if (get().version !== version || get().open?.id !== open.id) return;
    set((s) => ({ saving: false, open: s.open && { ...s.open, fits } }));
    if (!fits) maybePlan();
  } catch (e) {
    warn(e);
  }
}

export const pieces = (j: Job) => j.parts.reduce((n, p) => n + p.qty, 0);
/** The saw has been at it. */
export const ticked = (o: Opened) =>
  Object.values(o.progress).some((n) => n > 0) ||
  (o.plan?.materials.some((m) => m.sheets.some((s) => s.closed || s.moved.length > 0)) ?? false);

/** Plan by itself a moment after the last change, unless cutting has begun. */
function maybePlan() {
  clearTimeout(planTimer);
  const { open, boot: b, screen } = get();
  if (!open || !b?.setup.autoPlan || open.cutAt || ticked(open) || screen !== "job") return;
  const complete = open.job.parts.some((p) => p.qty > 0 && p.length > 0);
  if (!complete) return;
  planTimer = setTimeout(() => void plan(Math.min(4, 1.2 + pieces(open.job) / 80), false), 450);
}

/** Number of the newest search. An older one has nothing more to say. */
let run = 0;
function cancel() {
  run++;
  if (get().planning) void api.stopPlanning(true);
  return { planning: null };
}

/** Once cutting has begun, only what is left is planned again, unless `over` starts from nothing. */
export async function plan(seconds: number, long = true, over = false) {
  clearTimeout(planTimer);
  await flush();
  clearTimeout(planTimer);
  const { open } = get();
  if (!open || open.cutAt) return;
  if (ticked(open) && open.plan && !over) return set({ workshop: true, rescue: "rest" });
  const mine = ++run;
  const here = () => run === mine && get().open?.id === open.id;
  set({ planning: { share: 0, material: "", sheets: 0, long }, halted: null });
  const on = new Channel<{ share: number | null; material: string; sheets: number }>();
  on.onmessage = (t) => {
    if (here() && get().planning) set({ planning: { ...t, share: t.share ?? 0, long } });
  };
  try {
    const next = await api.planJob(open.id, seconds, on);
    if (!here()) return;
    const same = open.fits && open.plan && next.plan?.madeAt === open.plan.madeAt;
    set((s) => ({
      open: next,
      planning: null,
      pick: next.plan?.materials[s.pick.material]?.sheets[s.pick.sheet] ? s.pick : { material: 0, sheet: 0 },
    }));
    if (long && same) say("No better plan was found. The one you have stays.");
  } catch (e) {
    if (!here()) return;
    set({ planning: null });
    if (code(e) !== "stopped") set({ halted: message(e) });
  }
}

// ---- at the saw ------------------------------------------------------------

/** Go on with one of the plans worked out from the bench. */
export async function takeWay(way: number, x: Rescue): Promise<boolean> {
  const o = get().open;
  if (!o) return false;
  const next = await act(() => api.takeReplan(o.id, way));
  if (!next) return false;
  const [material, sheet] = x.next ?? [0, 0];
  set({ open: next, halted: null, pick: { material, sheet } });
  say("New plan in place. Every cut is checked.", { label: "Undo", run: () => void goBack() });
  return true;
}
export async function goBack() {
  const o = get().open;
  if (!o) return;
  await act(
    () => api.goBack(o.id),
    (next) => {
      set({ open: next, pick: { material: 0, sheet: 0 }, rescue: null });
      say("Back to the plan before, with its ticks");
    },
  );
}
export async function takeAim(objective: Objective): Promise<boolean> {
  const o = get().open;
  if (!o) return false;
  const next = await act(() => api.takeAim(o.id, objective));
  if (!next) return false;
  set((s) => ({
    open: next,
    pick: { material: 0, sheet: 0 },
    past: next.job === o.job ? s.past : [...s.past, { job: o.job, key: "" }],
    future: [],
  }));
  return true;
}

// ---- jobs ------------------------------------------------------------------

export const newJob = (name = "") =>
  act(
    () => api.newJob(name),
    (id) => void openJob(id, "parts"),
  );

export const removeJob = (row: { id: string; name: string }) =>
  act(async () => {
    await api.deleteThing("job", row.id, false);
    await loadRows();
    say(`${row.name || "Job"} deleted`, {
      label: "Undo",
      run: () =>
        void act(
          () => api.deleteThing("job", row.id, true),
          () => void loadRows(),
        ),
    });
  });

export async function progress(key: string, cuts: number) {
  const o = get().open;
  if (!o) return;
  const next = { ...o.progress, [key]: cuts };
  set({ open: { ...o, progress: next } });
  await act(() => api.setProgress(o.id, next));
}

export async function finish() {
  const o = get().open;
  if (!o) return;
  await flush();
  await act(async () => {
    const f = await api.finishJob(o.id);
    set({ open: await api.job(o.id), workshop: false });
    await loadRoom();
    const bits = [
      f.sheetsTaken && `${f.sheetsTaken} taken from stock`,
      f.offcutsUsed && `${f.offcutsUsed} ${f.offcutsUsed === 1 ? "offcut" : "offcuts"} used up`,
      f.offcutsMade && `${f.offcutsMade} new ${f.offcutsMade === 1 ? "offcut" : "offcuts"} on the rack`,
    ].filter(Boolean);
    say(`Job marked as cut. ${bits.join(", ")}`, { label: "Undo", run: () => void reopen() });
  });
}
export async function reopen() {
  const o = get().open;
  if (!o) return;
  await act(async () => {
    await api.reopenJob(o.id);
    set({ open: await api.job(o.id) });
    await loadRoom();
  });
}

/** Switch between the user's own workspace and the sample. */
export async function switchWorkspace(sample: boolean) {
  await flush();
  await act(async () => {
    await api.openWorkspace(sample);
    set({ open: null, screen: "jobs", rows: null, room: null, workshop: false });
    await boot();
    await loadRoom();
    await loadRows();
    const first = get().rows?.[0];
    if (sample && first) await openJob(first.id, "plan");
  });
}
