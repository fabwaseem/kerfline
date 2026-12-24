// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "@playwright/test";
import { App, FIXTURES } from "./app";

/** Speed of the release build: `RELEASE=1 SPEED=1 npx playwright test`. */
test("speed", async () => {
  test.setTimeout(110_000);
  const a = new App("speed");
  await a.start();
  const { page } = a;
  const out: string[] = [];
  const say = (what: string, ms: number[]) => {
    const s = [...ms].sort((x, y) => x - y);
    const at = (q: number) => (s[Math.min(s.length - 1, Math.floor(s.length * q))] ?? 0).toFixed(0);
    const line = `${what}: median ${at(0.5)} ms, 95th percentile ${at(0.95)} ms, worst ${at(1)} ms (${s.length} times)`;
    out.push(line);
    console.log(line);
  };
  /** From the input event to the frame that shows its effect. */
  const watch = () =>
    page.evaluate(() => {
      const w = window as unknown as { took: number[] };
      w.took = [];
      const on = (e: Event) =>
        requestAnimationFrame(() => setTimeout(() => w.took.push(performance.now() - e.timeStamp)));
      for (const t of ["keydown", "pointerdown"]) window.addEventListener(t, on, { capture: true });
    });
  const took = () =>
    page.evaluate(() => {
      const w = window as unknown as { took: number[] };
      const t = w.took;
      w.took = [];
      return t;
    });
  await a.sample();
  await a.size(1440, 900);
  await watch();
  await page.getByRole("tab", { name: "Parts" }).click();
  await took();
  for (let i = 0; i < 12; i++)
    for (const t of ["Plan", "Costs", "Parts"]) {
      await page.getByRole("tab", { name: t }).click();
      await page.waitForTimeout(60);
    }
  say("Changing tabs", await took());
  await page.keyboard.press("F9");
  await page.waitForTimeout(400);
  await took();
  for (let i = 0; i < 12; i++) {
    await page.keyboard.press("Space");
    await page.waitForTimeout(500);
  }
  say("Ticking a cut in the workshop", await took());
  await page.keyboard.press("w");
  await page.waitForTimeout(500);
  await page.locator(".piece").first().click();
  const t0 = Date.now();
  await page.getByRole("button", { name: "Plan from what is left" }).click();
  await page.getByRole("button", { name: "Use this plan" }).waitFor({ timeout: 20_000 });
  say("Replanning the kitchen from the bench", [Date.now() - t0]);
  await page.getByRole("button", { name: "Back to the saw" }).click();
  await page.keyboard.press("Escape");

  // The longest list that Kerfline takes: 5,000 lines.
  const jobs = await a.invoke<{ id: string; name: string }[]>("jobs");
  const id = jobs.find((j) => j.name === "Workbench")?.id;
  const full = await a.invoke<{ job: { parts: { id: string; label: string }[] } }>("job", { id });
  const one = full.job.parts[0];
  const parts = Array.from({ length: 5000 }, (_, i) => ({ ...one, id: `x${i}`, label: `Part ${i}`, qty: 1 }));
  await a.invoke("save_job", { id, job: { ...full.job, parts } });
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  const t1 = Date.now();
  await page.getByRole("row", { name: /Workbench/ }).click();
  await page.getByRole("tab", { name: "Parts" }).click();
  await page.locator('[data-row="0"] [data-cell="label"]').waitFor();
  say("Opening a job of 5,000 lines", [Date.now() - t1]);
  await page.locator('[data-row="3"] [data-cell="label"]').click();
  await page.waitForTimeout(300);
  await took();
  await page.keyboard.type("A much longer name", { delay: 50 });
  await page.waitForTimeout(200);
  say("Typing in it", await took());
  const frames = await page.evaluate(async () => {
    const all = [...document.querySelectorAll<HTMLElement>("*")].filter((e) => e.scrollHeight > 20_000);
    const el = all.at(-1) as HTMLElement;
    const f: number[] = [];
    let last = performance.now();
    for (let i = 0; i < 180; i++) {
      el.scrollTop += 400;
      await new Promise((r) => requestAnimationFrame(r));
      const now = performance.now();
      f.push(now - last);
      last = now;
    }
    return f.slice(2);
  });
  say("A frame while scrolling it", frames);
  writeFileSync(join(FIXTURES, "speed.txt"), out.join("\n"));
  await a.close();
});
