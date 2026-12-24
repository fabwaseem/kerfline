// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { test } from "@playwright/test";
import { App } from "./app";

const OUT = resolve(import.meta.dirname, "../docs/screenshots");
const AXE = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const SIZES = [
  [1440, 900, 1],
  [1024, 700, 1],
  [2560, 1440, 1],
  // 1440 × 900 pixels at 150%.
  [960, 640, 1.5],
] as const;

/** Every screen, dialog and state, light and dark, at the main size; the screens again at the others. */
test("gallery", async () => {
  test.setTimeout(600_000);
  mkdirSync(OUT, { recursive: true });
  const problems: string[] = [];
  const rules = new Set<string>();
  const own = new App("gallery-own");
  let a = own;
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const theme = async (t: string) => {
    await a.page.evaluate((x) => {
      document.documentElement.dataset.theme = x;
    }, t);
    await wait(90);
  };
  /** Text that is cut off without a hint, and things outside the window. */
  const audit = async (name: string) => {
    const bad = await a.page.evaluate(() => {
      const out: string[] = [];
      if (document.documentElement.scrollWidth > innerWidth) out.push("page scrolls sideways");
      for (const el of document.querySelectorAll<HTMLElement>("button,label,h1,h2,h3,dt,dd,p,th,span")) {
        const r = el.getBoundingClientRect();
        if (!r.width || !r.height || el.closest("[aria-hidden=true],.sr-only")) continue;
        const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent?.trim());
        if (!own) continue;
        const s = getComputedStyle(el);
        const cut = el.scrollWidth > el.clientWidth + 1 && s.overflow !== "visible" && s.display !== "inline";
        if (cut && !el.title && !el.closest("[title]")) out.push(`cut off: ${el.textContent?.slice(0, 50)}`);
        if (r.right > innerWidth + 1 && !el.closest("[data-scroll]"))
          out.push(`outside: ${el.textContent?.slice(0, 50)}`);
      }
      return out;
    });
    for (const b of new Set(bad)) problems.push(`${name}: ${b}`);
  };
  /** WCAG 2.2 A and AA rules that a program can check. */
  const access = async (name: string) => {
    const found = await a.page.evaluate(async (src) => {
      const w = window as unknown as {
        axe?: {
          run: (
            c: unknown,
            o: unknown,
          ) => Promise<{
            violations: { id: string; nodes: { target: string[]; failureSummary: string }[] }[];
          }>;
        };
      };
      if (!w.axe) new Function(src)();
      // biome-ignore lint/style/noNonNullAssertion: just loaded
      const x = await w.axe!.run(document, {
        runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
        rules: {
          region: { enabled: false },
          "page-has-heading-one": { enabled: false },
          "heading-order": { enabled: false },
        },
      });
      return x.violations.flatMap((v) =>
        v.nodes
          .slice(0, 3)
          .map((n) => `${v.id}: ${n.target.join(" ")} | ${n.failureSummary.split("\n")[1]?.trim()}`),
      );
    }, AXE);
    for (const f of found) rules.add(`${name}: ${f}`);
  };
  const shot = async (name: string, both = true) => {
    for (const t of both ? ["dark", "light"] : ["light"]) {
      await theme(t);
      await a.page.screenshot({ path: join(OUT, `${name}-${t}.png`), scale: "css" });
      await access(`${name}-${t}`);
    }
    await audit(name);
  };
  const esc = async () => {
    await a.page.keyboard.press("Escape");
    await wait(260);
  };
  const menu = (name: string) => a.page.getByRole("button", { name, exact: true }).click();

  // ---- an empty workshop
  await own.start();
  await own.size(1440, 900);
  await wait(2600);
  await shot("01-welcome");
  await own.own();
  await wait(300);
  await shot("02-parts-empty");
  await own.page.getByRole("tab", { name: "Plan" }).click();
  await wait(200);
  await shot("03-plan-empty");
  await own.page.getByRole("tab", { name: "Costs" }).click();
  await wait(300);
  await shot("04-costs-empty");
  await menu("Jobs");
  await wait(300);
  await own.page.keyboard.press("Tab");
  const jobs = await own.invoke<{ id: string }[]>("jobs");
  for (const j of jobs) await own.invoke("delete_thing", { kind: "job", id: j.id, restore: false });
  await menu("Settings");
  await menu("Jobs");
  await wait(400);
  await shot("05-jobs-empty");
  await menu("Stock room");
  await own.page.getByRole("button", { name: "Offcut rack" }).click();
  await wait(200);
  await shot("06-offcuts-empty");
  // A bad size.
  await own.page.keyboard.press("Control+n");
  await own.page.getByRole("tab", { name: "Parts" }).waitFor();
  await wait(300);
  const cell = (r: number, c: string) => own.page.locator(`[data-row="${r}"] [data-cell="${c}"]`);
  await cell(0, "label").fill("Shelf");
  await cell(0, "qty").fill("40");
  await cell(0, "length").fill("600");
  await cell(0, "width").fill("30o");
  await cell(0, "qty").focus();
  await wait(300);
  await shot("07-size-wrong");
  await cell(0, "width").fill("300");
  await cell(0, "width").press("Enter");
  await cell(0, "qty").fill("3");
  await cell(0, "length").fill("9000");
  await cell(0, "length").press("Enter");
  await own.page.getByRole("alert").filter({ hasText: "not placed" }).first().waitFor({ timeout: 12_000 });
  await own.page.getByRole("tab", { name: "Plan" }).click();
  await wait(300);
  await shot("09-part-too-long");
  await own.close();

  // ---- the sample
  a = new App("gallery-sample");
  await a.start();
  await a.size(1440, 900);
  await a.sample();
  const { page } = a;
  const tab = async (name: string) => {
    await page.getByRole("tab", { name }).click();
    await wait(350);
  };
  const open = async (name: RegExp) => {
    await menu("Jobs");
    await page.getByRole("row", { name }).click();
    await page.getByRole("tab", { name: "Plan" }).waitFor();
    await wait(400);
  };
  await wait(400);
  await shot("10-plan");
  await page.getByRole("button", { name: "Options" }).click();
  await wait(250);
  await shot("11-plan-options");
  await esc();
  for (let i = 0; i < 9; i++) await page.getByRole("button", { name: "One cut on" }).click();
  await wait(200);
  await shot("12-plan-step");
  await page.getByRole("button", { name: "Zoom in" }).click();
  await page.getByRole("button", { name: "Zoom in" }).click();
  await wait(200);
  await shot("13-plan-zoom", false);
  await page.keyboard.press("F9");
  await wait(400);
  for (let i = 0; i < 7; i++) {
    await page.keyboard.press("Space");
    await wait(520);
  }
  await shot("14-workshop");
  // The last cut is off, and a part is spoiled.
  await page.keyboard.press("w");
  await wait(500);
  await shot("50-bench-ask");
  await page.getByRole("radio", { name: "The last cut is off" }).click();
  await wait(100);
  await shot("51-bench-cut");
  await page.getByRole("radio", { name: "A piece is spoiled" }).click();
  await page.locator(".piece").first().click();
  await page.locator(".piece").nth(1).click();
  await page.getByRole("radio", { name: "Partly good" }).last().click();
  await wait(200);
  await shot("52-bench-spoiled");
  await page.getByRole("button", { name: "Plan from what is left" }).click();
  await page.getByRole("button", { name: "Use this plan" }).waitFor({ timeout: 20_000 });
  await wait(300);
  await shot("53-bench-result");
  await page.getByRole("button", { name: "Use this plan" }).click();
  await wait(500);
  await shot("54-workshop-piece");
  await esc();
  await page.getByRole("navigation", { name: "Sheets" }).getByRole("button", { name: /^1 / }).first().click();
  await wait(300);
  await shot("55-plan-after");
  await page.keyboard.press("F9");
  await wait(300);
  await page.keyboard.press("w");
  await page.getByRole("button", { name: /Go back to the plan/ }).click();
  await wait(500);
  await esc();
  await tab("Parts");
  await shot("15-parts");
  for (const n of [2, 3, 4])
    await page
      .getByRole("button", { name: /, select / })
      .nth(n)
      .click({ modifiers: ["Control"] });
  await wait(150);
  await shot("16-parts-selected");
  await page.getByRole("button", { name: "Clear the selection" }).click();
  await page.locator('[data-row="5"] [data-cell="tape"]').click();
  await wait(250);
  await shot("17-tape");
  await esc();
  await page.locator('[data-row="1"] [data-cell="material"]').click();
  await wait(250);
  await shot("18-material-list");
  await esc();
  await page.keyboard.press("Control+t");
  await wait(600);
  await shot("19-cabinet");
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: "Bookcase" }).click();
  await wait(500);
  await shot("20-bookcase", false);
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: "Drawer" }).click();
  await wait(500);
  await shot("21-drawer", false);
  await esc();
  const csv = join(a.saves, "parts.csv");
  writeFileSync(
    csv,
    "Part;Qty;Length;Width;Material;Grain;Cabinet\nTall side;2;2050;560;Birch plywood 18 mm;length;Larder\nLarder shelf;5;562;540;Birch plywood 18 mm;length;Larder\nLarder back;1;2050;596;Birch plywood 6 mm;;Larder\nBroken;1;12x;40;;;\n",
  );
  a.answer({ open: csv });
  await page.keyboard.press("Control+i");
  await wait(700);
  await shot("22-import");
  await esc();
  await page.keyboard.press("Control+p");
  await page.getByRole("img", { name: /^Page 1 of/ }).waitFor();
  await wait(1800);
  await shot("23-print");
  for (const [on, off, name] of [
    ["Quote", ["Cutting diagrams", "Parts list"], "59-print-quote"],
    ["Shopping list", ["Quote"], "60-print-shopping"],
    ["Cutting diagrams", ["Shopping list"], "61-print-diagrams"],
  ] as const) {
    await page.getByRole("checkbox", { name: on }).check();
    for (const o of off) await page.getByRole("checkbox", { name: o }).uncheck();
    await wait(900);
    await shot(name, false);
  }
  await page.getByRole("radio", { name: "Part labels" }).click();
  await wait(2000);
  await shot("24-print-labels");
  await esc();
  await tab("Costs");
  await wait(300);
  await shot("25-costs");
  await page.keyboard.press("Control+k");
  await wait(250);
  await shot("26-palette");
  await esc();
  await page.keyboard.press("F1");
  await wait(250);
  await shot("27-shortcuts");
  await esc();
  await open(/Workbench/);
  await page.getByRole("navigation", { name: "Sheets" }).getByRole("button", { name: /^1 / }).last().click();
  await wait(300);
  await shot("28-plan-lengths");
  await page.keyboard.press("F9");
  await wait(400);
  await shot("29-workshop-lengths");
  await esc();
  await open(/Walnut/);
  await shot("30-plan-inches");
  await page.getByRole("button", { name: "Compare" }).click();
  await wait(400);
  await shot("56-comparing", false);
  await page.getByRole("button", { name: /Least waste$/ }).waitFor({ timeout: 25_000 });
  await shot("57-compare");
  await esc();
  await menu("Jobs");
  await wait(300);
  await shot("31-jobs");
  // Windows high contrast.
  await page.emulateMedia({ forcedColors: "active" });
  await wait(150);
  await shot("62-high-contrast-jobs", false);
  await open(/Walnut/);
  await shot("62-high-contrast-plan", false);
  await page.keyboard.press("F9");
  await wait(400);
  await shot("62-high-contrast-workshop", false);
  await esc();
  await page.emulateMedia({ forcedColors: "none" });
  await page.getByRole("button", { name: "Jobs", exact: true }).click();
  await wait(200);
  for (const n of [0, 1]) await page.getByRole("checkbox").nth(n).check();
  await wait(100);
  await shot("58-jobs-chosen");
  await page.getByRole("button", { name: "Clear", exact: true }).click();
  await menu("Stock room");
  await wait(300);
  await shot("32-stock-room");
  await page.getByRole("button", { name: /^Offcut rack/ }).click();
  await wait(200);
  await shot("33-offcuts");
  await page.getByRole("button", { name: /^Edge tape/ }).click();
  await wait(200);
  await shot("34-tape-list");
  await menu("Settings");
  await wait(250);
  await shot("35-settings");
  await page.getByRole("button", { name: "Restore a backup" }).click();
  await wait(250);
  await shot("36-restore");
  await esc();
  // A very long message has its own place.
  await open(/Harbour/);
  await a.invoke("save_setup", {
    setup: { ...(await a.invoke<{ setup: object }>("boot")).setup },
  });
  await page.getByLabel("Job name").fill(`Kitchen with ${"a very long name ".repeat(9)}`.slice(0, 150));
  await page.getByLabel("Job name").press("Enter");
  await wait(500);
  await a.size(1024, 700);
  await page.getByRole("button", { name: "Export" }).click();
  await page.getByRole("menuitem", { name: /Parts list/ }).click();
  await page.locator("[data-note]").waitFor();
  await wait(200);
  await shot("37-long-path");
  // Every screen at every size.
  for (const [w, h, s] of SIZES.slice(1)) {
    await a.size(w, h, s);
    const at = `${w}x${h}`;
    for (const t of ["Parts", "Plan", "Costs"]) {
      await tab(t);
      await shot(`40-${at}-${t.toLowerCase()}`, false);
    }
    await page.keyboard.press("Control+t");
    await wait(500);
    await shot(`40-${at}-cabinet`, false);
    await esc();
    await page.keyboard.press("F9");
    await wait(400);
    await shot(`40-${at}-workshop`, false);
    await page.keyboard.press("w");
    await wait(400);
    await page.locator(".piece").first().click();
    await wait(150);
    await shot(`40-${at}-bench`, false);
    await page.getByRole("button", { name: "Back to the saw" }).click();
    await esc();
    await menu("Stock room");
    await page.getByRole("button", { name: /^Birch plywood 18/ }).click();
    await wait(200);
    await shot(`40-${at}-stock-room`, false);
    await menu("Settings");
    await wait(200);
    await shot(`40-${at}-settings`, false);
    await open(/Kitchen with/);
  }
  await a.close();
  writeFileSync(join(OUT, "../../.fixtures/axe.txt"), [...rules].join("\n"));
  writeFileSync(join(OUT, "../../.fixtures/gallery.txt"), problems.join("\n"));
  console.log(problems.length ? `LOOK AT:\n${problems.join("\n")}` : "Nothing is cut off.");
});
