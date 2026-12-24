// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "@playwright/test";
import { App } from "./app";

type Room = {
  materials: { id: string; name: string; sizes: { onHand: number }[] }[];
  offcuts: { tag: string; materialId: string }[];
};

test.describe
  .serial("the sample workshop", () => {
    let a: App;
    test.beforeAll(async () => {
      a = await new App("sample").start();
      await a.sample();
    });
    test.afterAll(async () => {
      await a.close();
    });

    test("opens on a finished plan, labelled as a sample", async () => {
      await expect(a.page.getByText("Sample workshop", { exact: true })).toBeVisible();
      await expect(a.page.getByRole("heading", { name: "Sheet 1 of 3" })).toBeVisible();
      await expect(a.page.getByText("Every cut checked")).toBeVisible();
    });

    test("cuts play, step and scrub in order", async () => {
      const { page } = a;
      const list = page.getByRole("complementary", { name: "Cut list" });
      await page.getByRole("button", { name: "One cut on" }).click();
      await page.getByRole("button", { name: "One cut on" }).click();
      await expect(list.locator("[aria-current=step]")).toContainText("2");
      await page.getByRole("button", { name: "Play the cuts in order" }).click();
      await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
      await expect(list.locator("[aria-current=step]")).toContainText("5", { timeout: 15_000 });
      await page.getByRole("button", { name: "Pause" }).click();
      const all = Number(await page.getByRole("slider").getAttribute("max"));
      await page.getByRole("slider").fill(String(all));
      await expect(page.getByText(`All ${all} cuts made`)).toBeVisible();
      await page.getByRole("button", { name: "Whole plan" }).click();
    });

    test("workshop mode ticks off cuts, remembers them and takes the stock", async () => {
      test.setTimeout(120_000);
      const { page } = a;
      const before = await a.invoke<Room>("room");
      await page.keyboard.press("F9");
      const main = page.getByRole("main", { name: "Workshop mode" });
      await expect(main.getByText(/^Cut 1 of/)).toBeVisible();
      await page.keyboard.press("Space");
      await expect(main.getByText(/^Cut 2 of/)).toBeVisible();
      await page.keyboard.press("Backspace");
      await expect(main.getByText(/^Cut 1 of/)).toBeVisible();
      await main.getByRole("button", { name: "Cut made" }).click();
      await expect(main.getByText(/^Cut 2 of/)).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(page.getByText(/^1 of \d+$/).first()).toBeVisible();

      // The rest of a long job is ticked through the same command the button uses.
      const jobs = await a.invoke<{ id: string; name: string }[]>("jobs");
      const id = jobs.find((j) => j.name === "Harbour Lane kitchen")?.id;
      const o = await a.invoke<{
        plan: { materials: { material: { id: string }; sheets: { cuts: unknown[] }[] }[] };
      }>("job", { id });
      const progress: Record<string, number> = {};
      for (const m of o.plan.materials)
        for (const [i, s] of m.sheets.entries()) progress[`${m.material.id}/${i + 1}`] = s.cuts.length;
      const last = Object.keys(progress).at(-1) as string;
      progress[last] = (progress[last] as number) - 1;
      await a.invoke("set_progress", { id, progress });
      await page.getByRole("button", { name: "Jobs", exact: true }).click();
      await page.getByRole("row", { name: /Harbour Lane/ }).click();
      await page.keyboard.press("F9");
      await expect(main.getByText(/^Cut \d+ of \d+/)).toBeVisible();
      await page.keyboard.press("Space");
      await expect(main.getByText("Everything is cut")).toBeVisible();
      await main.getByRole("button", { name: "Mark job as cut" }).click();
      await expect(page.locator("[data-note]")).toContainText("Job marked as cut");
      const after = await a.invoke<Room>("room");
      const birch = (r: Room) => r.materials.find((m) => m.name === "Birch plywood 18 mm")?.sizes[0]?.onHand;
      expect(birch(before)).toBe(2);
      expect(birch(after)).toBe(0);
      expect(after.offcuts.length).toBeGreaterThan(before.offcuts.length);
      await page.getByRole("button", { name: "Undo", exact: true }).last().click();
      await expect.poll(async () => birch(await a.invoke<Room>("room"))).toBe(2);
      expect((await a.invoke<Room>("room")).offcuts.length).toBe(before.offcuts.length);
    });

    test("costs add up and the quote follows a change", async () => {
      const { page } = a;
      await page.getByRole("tab", { name: "Costs" }).click();
      const quote = page.getByRole("complementary", { name: "Quote" });
      await quote.getByLabel("Markup in percent").fill("0");
      await quote.getByLabel("Tax in percent").fill("0");
      await quote.getByLabel("Hours of work").fill("1:30");
      await quote.getByLabel("Price of an hour").fill("40");
      await quote.getByLabel("Price of an hour").press("Enter");
      await expect(quote.getByText("€60.00")).toBeVisible();
      const sums = await quote.innerText();
      const n = (label: string) =>
        Number(new RegExp(`${label}[^€]*€([\\d,.]+)`).exec(sums)?.[1]?.replace(/,/g, ""));
      const total = n("Sheets and lengths") + n("Edge tape") + n("Hardware and other") + 60;
      expect(n("Total")).toBeCloseTo(total, 2);
      await page.getByRole("button", { name: "Add", exact: true }).click();
      await page.getByLabel("What").last().fill("Delivery");
      await page
        .getByLabel(/^Price of one/)
        .last()
        .fill("25");
      await page
        .getByLabel(/^Price of one/)
        .last()
        .press("Enter");
      await expect(
        quote.getByText(`€${(total + 25).toLocaleString("en-GB", { minimumFractionDigits: 2 })}`).last(),
      ).toBeVisible();
    });

    test("the inch job reads and writes fractions", async () => {
      const { page } = a;
      await page.getByRole("button", { name: "Jobs", exact: true }).click();
      await page.getByRole("row", { name: /Walnut bookcase/ }).click();
      await page.getByRole("tab", { name: "Parts" }).click();
      const len = page.locator('[data-row="0"] [data-cell="length"]');
      await len.fill("5' 11 7/8");
      await len.press("Enter");
      await expect(len).toHaveValue("71 7/8");
      await len.fill("71 1/128");
      await len.press("Enter");
      await expect(len).toHaveAttribute("aria-invalid", "true");
      await len.press("Escape");
      await expect(len).toHaveValue("71 7/8");
    });

    test("the stock room keeps materials, tape and offcuts, and deleting can be undone", async () => {
      const { page } = a;
      await page.getByRole("button", { name: "Stock room" }).click();
      await page.getByRole("button", { name: "Add a sheet material" }).click();
      const name = page.getByLabel("Name of the material");
      await expect(name).toHaveValue("New sheet material");
      await name.fill("Beech 27 mm");
      await name.press("Enter");
      await expect(page.getByRole("button", { name: "Beech 27 mm" })).toBeVisible();
      await page.getByLabel("Width of the saw cut").fill("2.8");
      await page.getByLabel("Width of the saw cut").press("Enter");
      await page.getByRole("button", { name: "Add an offcut" }).click();
      await expect(page.getByLabel(/^Number of K/)).toBeVisible();
      await page.getByRole("button", { name: "More" }).click();
      await page.getByRole("menuitem", { name: "Delete" }).click();
      await expect(page.getByRole("button", { name: "Beech 27 mm" })).toHaveCount(0);
      await page.getByRole("contentinfo").getByRole("button", { name: "Undo" }).click();
      await expect(page.getByRole("button", { name: "Beech 27 mm" })).toBeVisible();
      await page.getByRole("button", { name: /Edge tape/ }).click();
      await page.getByRole("button", { name: "Add a tape" }).click();
      await expect(page.getByLabel("Name of the tape").last()).toHaveValue("New edge tape");
    });

    test("jobs are copied, found, deleted and brought back", async () => {
      const { page } = a;
      await page.getByRole("button", { name: "Jobs", exact: true }).click();
      const row = page.getByRole("row", { name: /Workbench/ });
      await row.getByRole("button", { name: /^More/ }).click();
      await page.getByRole("menuitem", { name: "Duplicate" }).click();
      await expect(row).toHaveCount(2);
      await row.first().focus();
      await page.keyboard.press("Delete");
      await expect(row).toHaveCount(1);
      await page.getByRole("contentinfo").getByRole("button", { name: "Undo" }).click();
      await expect(row).toHaveCount(2);
      await page.keyboard.press("Control+f");
      await page.keyboard.type("okafor");
      await expect(page.getByRole("grid", { name: "Jobs" }).getByRole("row")).toHaveCount(1);
    });

    test("the palette runs commands, finds jobs and changes the appearance", async () => {
      const { page } = a;
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find or do" }).fill("dark");
      await expect(page.getByRole("option", { name: "Dark appearance" })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      await page.keyboard.press("Enter");
      await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox", { name: "Find or do" }).fill("harbour");
      await expect(page.getByRole("option", { name: /Harbour Lane/ })).toHaveAttribute(
        "aria-selected",
        "true",
      );
      await page.keyboard.press("Enter");
      await expect(page.getByLabel("Job name")).toHaveValue("Harbour Lane kitchen");
      await page.keyboard.press("F1");
      await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
      await page.keyboard.press("Escape");
    });

    test("settings are kept, everything is backed up and restored", async () => {
      const { page } = a;
      await page.keyboard.press("Control+,");
      await page.getByLabel("Name", { exact: true }).fill("Bench & Co");
      await page.getByLabel("Name", { exact: true }).press("Enter");
      await page.getByRole("button", { name: "Back up everything" }).click();
      const note = page.locator("[data-note]");
      await expect(note).toContainText("Saved as");
      const zip = (await note.innerText()).replace("Saved as ", "");
      await page.getByRole("button", { name: "Jobs", exact: true }).click();
      await page
        .getByRole("row", { name: /Workbench/ })
        .first()
        .focus();
      await page.keyboard.press("Delete");
      await expect(page.getByRole("row", { name: /Workbench/ })).toHaveCount(1);
      a.answer({ open: zip });
      await page.keyboard.press("Control+,");
      await page.getByRole("button", { name: "Restore a backup" }).click();
      await page.getByRole("button", { name: "Choose a backup" }).click();
      await expect(note).toContainText("Backup restored");
      await expect(page.getByLabel("Name", { exact: true })).toHaveValue("Bench & Co");
      await page.getByRole("button", { name: "Jobs", exact: true }).click();
      await expect(page.getByRole("row", { name: /Workbench/ })).toHaveCount(2);
    });

    test("About leads to the maker, the licence, the notices and the source, only when clicked", async () => {
      const { page } = a;
      await page.getByRole("button", { name: "Settings", exact: true }).click();
      expect(a.asked).not.toContain("fabwaseem");
      await page.getByRole("button", { name: "Waseem Anjum" }).click();
      await expect.poll(() => a.asked).toContain("https://fabwaseem.com/");
      await page.getByRole("button", { name: "Open-source notices" }).click();
      await expect.poll(() => a.asked).toContain("THIRD_PARTY.txt");
      await page.getByRole("button", { name: "GNU AGPL, version 3" }).click();
      await expect.poll(() => a.asked).toContain("LICENSE.txt");
      await page.getByRole("button", { name: "Source code" }).click();
      await expect.poll(() => a.asked).toContain("https://github.com/fabwaseem/kerfline");
    });

    test("a restored backup opens as one's own workshop", async () => {
      await expect(a.page.getByText("Sample workshop", { exact: true })).toHaveCount(0);
    });
  });
