// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { chromium, expect, test } from "@playwright/test";
import { App } from "./app";

type Sheet = { cuts: { fence: number; trim: boolean }[]; piece: unknown; placed: unknown[] };
type Job = {
  fits: boolean;
  progress: Record<string, number>;
  canGoBack: boolean;
  job: { parts: { qty: number }[] };
  plan: { materials: { sheets: Sheet[]; unplaced: unknown[] }[] };
};

test.describe
  .serial("when it goes wrong at the saw", () => {
    const a = new App("rescue");
    test.beforeAll(async () => {
      await a.start();
      await a.size(1440, 900);
      await a.sample();
    });
    test.afterAll(async () => {
      await a.close();
    });
    const kitchen = async () => {
      const jobs = await a.invoke<{ id: string; name: string }[]>("jobs");
      const id = jobs.find((j) => j.name === "Harbour Lane kitchen")?.id;
      return a.invoke<Job>("job", { id });
    };
    const main = () => a.page.getByRole("main", { name: "Workshop mode" });
    const tick = async (n: number) => {
      for (let i = 0; i < n; i++) {
        const now = await main()
          .getByText(/^Cut \d+ of/)
          .innerText();
        await a.page.keyboard.press("Space");
        await expect(main().getByText(now, { exact: true })).toBeHidden();
      }
    };

    test("a cut in the wrong place is planned around, and can be undone", async () => {
      test.setTimeout(60_000);
      const { page } = a;
      await page.keyboard.press("F9");
      await expect(main().getByRole("button", { name: "Something went wrong" })).toBeDisabled();
      const s = (await kitchen()).plan.materials[0]?.sheets[0] as Sheet;
      const first = s.cuts.findIndex((c) => !c.trim);
      await tick(first + 1);
      await page.keyboard.press("w");
      await main().getByRole("radio", { name: "The last cut is off" }).click();
      const really = main().getByLabel("Measure the piece that came off at the fence");
      const planned = (s.cuts[first]?.fence as number) / 1e6;
      await really.fill(String(planned - 30));
      await really.press("Enter");
      await expect(main().getByText("The bench shows the pieces as they really are now.")).toBeVisible();
      await main().getByRole("button", { name: "Plan from what is left" }).click();
      await expect(main().getByRole("heading", { name: /needed|saved|no wood/ })).toBeVisible({
        timeout: 15_000,
      });
      await expect(main().getByText("Write these numbers on the pieces")).toBeVisible();
      await main().getByRole("button", { name: "Use this plan" }).click();
      await expect(page.locator("[data-note]")).toContainText("New plan in place");
      await expect(main().getByText(/^piece 1$/)).toBeVisible();
      const after = await kitchen();
      expect(after.fits && after.canGoBack).toBe(true);
      expect(after.plan.materials.flatMap((m) => m.sheets).some((x) => x.piece)).toBe(true);
      await page.getByRole("button", { name: "Undo", exact: true }).last().click();
      await expect.poll(async () => (await kitchen()).canGoBack).toBe(false);
      const back = await kitchen();
      expect(Object.values(back.progress)).toEqual([first + 1]);
      expect(back.plan.materials[0]?.sheets[0]?.cuts.length).toBe(s.cuts.length);
    });

    test("a spoiled part is made again from a leftover, by keyboard alone", async () => {
      test.setTimeout(60_000);
      const { page } = a;
      await page.keyboard.press("Escape");
      await page.keyboard.press("F9");
      const left = await main()
        .getByText(/^Cut \d+ of/)
        .innerText();
      const [n, all] = (left.match(/\d+/g) as string[]).map(Number) as [number, number];
      await tick(all - n + 1);
      await page.keyboard.press("w");
      const piece = main().getByRole("button", { name: /\d.*×/ }).filter({ hasNotText: "Leftover" }).first();
      await piece.focus();
      await page.keyboard.press("Enter");
      await expect(piece).toHaveAccessibleName(/^Spoiled/);
      const go = main().getByRole("button", { name: "Plan from what is left" });
      await go.focus();
      await page.keyboard.press("Enter");
      await expect(main().getByText("1 spoiled part is made again")).toBeVisible({ timeout: 15_000 });
      await expect(main().getByRole("heading", { level: 1 })).toBeFocused();
      await main().getByRole("button", { name: "Use this plan" }).focus();
      await page.keyboard.press("Enter");
      await expect.poll(async () => (await kitchen()).canGoBack).toBe(true);
      expect((await kitchen()).fits).toBe(true);
    });

    test("a change of the job halfway plans only the rest", async () => {
      test.setTimeout(60_000);
      const { page } = a;
      await page.keyboard.press("Escape");
      const before = await kitchen();
      await page.getByRole("tab", { name: "Parts" }).click();
      const qty = page.locator('[data-row="0"] [data-cell="qty"]');
      await qty.fill(String(Number(await qty.inputValue()) + 1));
      await qty.press("Enter");
      await page.getByRole("tab", { name: "Plan" }).click();
      await page.getByRole("button", { name: "Plan the rest" }).click();
      await main().getByRole("button", { name: "Use this plan" }).click({ timeout: 15_000 });
      await expect.poll(async () => (await kitchen()).fits).toBe(true);
      const after = await kitchen();
      const ticks = (j: Job) => Object.values(j.progress).reduce((n, x) => n + x, 0);
      expect(ticks(after)).toBeGreaterThanOrEqual(ticks(before));
    });

    test("the page for a phone works on its own", async () => {
      const { page } = a;
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: "Export" }).click();
      await page.getByRole("menuitem", { name: /Page for a phone/ }).click();
      await expect(page.locator("[data-note]")).toContainText("Saved as");
      const file = readdirSync(a.saves).find((f) => f.endsWith(".html")) as string;
      expect(readFileSync(join(a.saves, file), "utf8")).not.toMatch(/https?:\/\/(?!www\.w3\.org)/);
      // Another browser, the size of a phone, without a network.
      const b = await chromium.launch({ channel: "msedge" });
      try {
        const c = await b.newContext({ viewport: { width: 390, height: 780 }, offline: true });
        const p = await c.newPage();
        const errors: string[] = [];
        p.on("pageerror", (e) => errors.push(e.message));
        p.on("console", (m) => m.type() === "error" && errors.push(m.text()));
        await p.goto(`file:///${join(a.saves, file).replaceAll("\\", "/").replaceAll(" ", "%20")}`);
        const line = p.locator(".n");
        const from = await line.innerText();
        await p.getByRole("button", { name: "Cut made" }).click();
        await expect(line).not.toHaveText(from);
        const now = await line.innerText();
        await p.reload();
        await expect(line).toHaveText(now);
        await p.screenshot({ path: join(a.saves, "../../shots/phone.png") });
        expect(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        expect(errors).toEqual([]);
      } finally {
        await b.close();
      }
    });

    test("plans are compared and jobs are cut together", async () => {
      test.setTimeout(60_000);
      const { page } = a;
      await page.getByRole("button", { name: "Jobs", exact: true }).click();
      for (const n of [/^Choose Workbench/, /^Choose Harbour/])
        await page.getByRole("checkbox", { name: n }).check();
      const box = page.getByRole("checkbox", { name: /^Choose Workbench/ });
      await box.focus();
      await page.keyboard.press("Space");
      await expect(box).not.toBeChecked();
      await page.keyboard.press("Space");
      await expect(box).toBeChecked();
      await page.getByRole("button", { name: "Cut together" }).click();
      await expect(page.getByRole("textbox", { name: "Job name" })).toHaveValue(/ \+ /);
      await expect(page.getByText("Every cut checked")).toBeVisible({ timeout: 20_000 });
      await page.getByRole("tab", { name: "Costs" }).click();
      await expect(page.getByRole("heading", { name: "Stock by cabinet" })).toBeVisible();
      await page.getByRole("tab", { name: "Plan" }).click();
      const waste = page.locator("dl > div", { hasText: "Waste" });
      const today = Number(/[\d.]+/.exec((await waste.textContent()) ?? "")?.[0]);
      await page.getByRole("button", { name: "Compare" }).click();
      const d = page.getByRole("dialog", { name: "Compare plans" });
      await expect(d.getByRole("row")).toHaveCount(5, { timeout: 25_000 });
      // Nobody may beat an aim at its own figure, unless with more sheets.
      const rows = await d
        .locator("tbody tr")
        .evaluateAll((all) =>
          all.map((r) =>
            [...r.querySelectorAll("td")].map((c) => Number(/[\d.]+(?=%?$)/.exec(c.textContent ?? "")?.[0])),
          ),
        );
      const [least, , , easy] = rows as [number[], number[], number[], number[]];
      expect(least[2]).toBeLessThanOrEqual(today);
      for (const r of rows) {
        expect(least[2]).toBeLessThanOrEqual(r[2] as number);
        if (r[0] === easy[0]) expect(easy[5]).toBeLessThanOrEqual(r[5] as number);
        expect(easy[0]).toBeLessThanOrEqual(r[0] as number);
      }
      await d.getByRole("button", { name: "Use Easiest to cut" }).click();
      await expect(d).toBeHidden();
      await expect(page.getByRole("combobox", { name: "Plan for" })).toContainText("Easiest to cut");
    });
  });
