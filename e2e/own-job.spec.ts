// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { App } from "./app";

/** From an empty PC to a printed plan, the way a new owner does it. */
test.describe
  .serial("a job of one's own", () => {
    let a: App;
    test.beforeAll(async () => {
      a = await new App("own-job").start();
    });
    test.afterAll(async () => {
      await a.close();
    });
    const cell = (row: number, name: string) => a.page.locator(`[data-row="${row}"] [data-cell="${name}"]`);
    const planned = () => expect(a.page.getByText("Every cut checked")).toBeVisible({ timeout: 25_000 });

    test("first run asks for units and money, then opens a job", async () => {
      await a.own();
      await expect(cell(0, "label")).toBeFocused();
    });

    test("parts are typed without the mouse, and the plan follows by itself", async () => {
      const { page } = a;
      await page.keyboard.type("Side");
      await page.keyboard.press("Tab");
      await page.keyboard.type("4");
      await page.keyboard.press("Tab");
      await page.keyboard.type("72 cm");
      await page.keyboard.press("Tab");
      await page.keyboard.type("560");
      await page.keyboard.press("Enter");
      await expect(cell(0, "length")).toHaveValue("720");
      await cell(1, "label").focus();
      await page.keyboard.type("Shelf");
      await page.keyboard.press("Tab");
      await page.keyboard.type("6");
      await page.keyboard.press("Tab");
      await page.keyboard.type('23 1/2"');
      await page.keyboard.press("Tab");
      await page.keyboard.type("300");
      await page.keyboard.press("Tab");
      await expect(cell(1, "length")).toHaveValue("596.9");
      await expect(page.getByText("10 parts in 2 lines")).toBeVisible();
      await planned();
    });

    test("a size that cannot be read stays, with the reason", async () => {
      await cell(1, "width").fill("30o");
      await cell(1, "qty").focus();
      await expect(cell(1, "width")).toHaveAttribute("aria-invalid", "true");
      await expect(a.page.getByRole("alert").filter({ hasText: "is not a size" })).toBeVisible();
      await cell(1, "width").fill("300");
      await cell(1, "width").press("Enter");
      await expect(cell(1, "width")).not.toHaveAttribute("aria-invalid", "true");
    });

    test("grain, tape, copying from above, undo and redo", async () => {
      const { page } = a;
      await cell(0, "grain").click();
      await expect(cell(0, "grain")).toHaveAccessibleName(/along the width/);
      await cell(0, "tape").click();
      await page.getByRole("button", { name: "Both long" }).click();
      await expect(page.getByRole("button", { name: "Top long side" })).toHaveAttribute(
        "aria-pressed",
        "true",
      );
      await page.getByRole("button", { name: "Left short side" }).click();
      await page.keyboard.press("Escape");
      await cell(1, "grain").focus();
      await page.keyboard.press("Control+d");
      await expect(cell(1, "grain")).toHaveAccessibleName(/along the width/);
      await page.keyboard.press("Control+z");
      await expect(cell(1, "grain")).toHaveAccessibleName(/along the length/);
      await page.keyboard.press("Control+y");
      await expect(cell(1, "grain")).toHaveAccessibleName(/along the width/);
      const saved = await a.invoke<{ id: string }[]>("jobs");
      await expect
        .poll(async () => {
          const j = await a.invoke<{ job: { parts: { edges: { l1: string | null; w1: string | null } }[] } }>(
            "job",
            {
              id: saved[0]?.id,
            },
          );
          return [Boolean(j.job.parts[0]?.edges.l1), Boolean(j.job.parts[0]?.edges.w1)];
        })
        .toEqual([true, true]);
    });

    test("rows are pasted from a spreadsheet, with bad ones named", async () => {
      const { page } = a;
      await cell(0, "label").focus();
      await page.evaluate(() => {
        const d = new DataTransfer();
        d.setData(
          "text/plain",
          "Part\tQty\tLength\tWidth\tNote\nDoor\t2\t715\t396\thinge left\nDrawer front\t3\t596\t140\t\nBroken\t1\tabc\t100\t\n",
        );
        document.activeElement?.dispatchEvent(
          new ClipboardEvent("paste", { clipboardData: d, bubbles: true, cancelable: true }),
        );
      });
      const dialog = page.getByRole("dialog", { name: "Import parts" });
      await expect(dialog.getByText("2 lines ready")).toBeVisible();
      await expect(dialog.getByRole("alert")).toContainText("Row 4");
      await dialog.getByRole("button", { name: "Add 2 lines" }).click();
      await expect(cell(2, "label")).toHaveValue("Door");
      await expect(cell(3, "width")).toHaveValue("140");
      await expect(page.getByText("15 parts in 4 lines")).toBeVisible({ timeout: 9_000 });
    });

    test("a CSV file is imported, and its columns can be corrected", async () => {
      const { page } = a;
      const f = join(a.saves, "list.csv");
      writeFileSync(f, "a;b;c;d\nPlinth;2;1200,5;100\n");
      a.answer({ open: f });
      await page.keyboard.press("Control+i");
      const dialog = page.getByRole("dialog", { name: "Import parts" });
      await dialog.waitFor();
      for (const [i, name] of ["Part name", "Quantity", "Length", "Width"].entries()) {
        await dialog.getByRole("combobox", { name: `Column ${i + 1}` }).click();
        await page.getByRole("option", { name, exact: true }).click();
        // The list fades out before the next one can open.
        await expect(page.getByRole("option", { name: "Leave out" })).toBeHidden();
      }
      await dialog.getByRole("checkbox").setChecked(true);
      await dialog.getByRole("button", { name: "Add 1 line" }).click();
      await expect(cell(4, "length")).toHaveValue("1200.5");
    });

    test("a cabinet makes its own parts", async () => {
      const { page } = a;
      await page.keyboard.press("Control+t");
      const dialog = page.getByRole("dialog");
      await dialog.getByRole("combobox", { name: "Kind" }).click();
      await page.getByRole("option", { name: "Wall cabinet" }).click();
      await expect(dialog.getByRole("img", { name: "The finished piece" })).toBeVisible();
      await dialog.getByRole("button", { name: /^Add \d+ parts/ }).click();
      await expect(cell(5, "group")).toHaveValue("Wall cabinet");
    });

    test("a job of any size is planned, with nothing to unlock", async () => {
      const { page } = a;
      await planned();
      await expect(page.getByText(/free version|licen[cs]e key|\bPro\b/i)).toHaveCount(0);
    });

    test("lengths are planned beside sheets", async () => {
      const { page } = a;
      await page.getByRole("tab", { name: "Parts" }).click();
      const list = page.locator('[data-cell="label"][placeholder="Add a part"]');
      await list.scrollIntoViewIfNeeded();
      await list.fill("Batten");
      const row = page.locator("[data-row]").filter({ has: page.locator('input[value="Batten"]') });
      const n = await row.getAttribute("data-row");
      const at = (c: string) => page.locator(`[data-row="${n}"] [data-cell="${c}"]`);
      await at("material").click();
      const bar = page
        .getByRole("option")
        .filter({ hasText: /Pine|Timber|45|38/ })
        .last();
      await bar.click();
      await at("length").fill("900");
      await at("length").press("Enter");
      await at("qty").fill("4");
      await at("qty").press("Enter");
      await expect(at("width")).toBeDisabled();
      await planned();
      await page.getByRole("tab", { name: "Plan" }).click();
      await page
        .getByRole("navigation", { name: "Sheets" })
        .getByRole("button", { name: /^1 / })
        .last()
        .click();
      await expect(page.getByRole("heading", { name: /^Length 1 of/ })).toBeVisible();
    });

    test("every aim and option gives a plan that passes the checker", async () => {
      const { page } = a;
      for (const name of ["Fewest sheets", "Lowest cost", "Easiest to cut", "Least waste"]) {
        await page.getByRole("combobox", { name: "Plan for" }).click();
        await page.getByRole("option", { name: new RegExp(name) }).click();
        await planned();
      }
      await page.getByRole("button", { name: "Options" }).click();
      await page.getByRole("radio", { name: "Rip" }).click();
      await page.getByRole("checkbox", { name: /smaller by the edge tape/ }).check();
      await page.keyboard.press("Escape");
      await planned();
      const [job] = await a.invoke<{ id: string }[]>("jobs");
      const o = await a.invoke<{
        plan: {
          materials: { material: { kind: string }; sheets: { cuts: { trim: boolean; axis: string }[] }[] }[];
        };
      }>("job", { id: job?.id });
      for (const m of o.plan.materials.filter((x) => x.material.kind === "sheet"))
        for (const s of m.sheets) expect(s.cuts.find((c) => !c.trim)?.axis ?? "along").toBe("along");
    });

    test("PDF, labels, CSV and DXF are written, and the PDF printer gets the pages", async () => {
      test.setTimeout(90_000);
      const { page } = a;
      await page.keyboard.press("Control+p");
      const dialog = page.getByRole("dialog", { name: "Print" });
      await dialog.getByRole("img", { name: /^Page 1 of/ }).waitFor();
      await dialog.getByRole("button", { name: "Save as PDF" }).click();
      const strip = page.locator("[data-note]");
      await expect(strip).toContainText("cutting plan.pdf");
      await dialog.getByRole("radio", { name: "Part labels" }).click();
      await expect(dialog.getByRole("img", { name: /^Page 1 of/ })).toBeVisible();
      await dialog.getByRole("button", { name: "Save as PDF" }).click();
      await expect(strip).toContainText("labels.pdf");
      await dialog.getByRole("radio", { name: "Pages" }).click();
      await dialog.getByRole("combobox", { name: "Printer" }).click();
      await page.getByRole("option", { name: "Microsoft Print to PDF" }).click();
      await dialog.getByRole("img", { name: /^Page 1 of/ }).waitFor();
      await dialog.getByRole("button", { name: "Print", exact: true }).click();
      await expect(strip).toContainText("sent to Microsoft Print to PDF", { timeout: 40_000 });
      await expect
        .poll(() => readFileSync(join(a.saves, "printed.pdf")).subarray(0, 5).toString(), { timeout: 20_000 })
        .toBe("%PDF-");
      for (const [item, what] of [
        ["Parts list", /Side/],
        ["Cut list", /,rip,/],
        ["Shopping list", /\d/],
        ["Sheets with parts and cuts", /ENTITIES/],
      ] as const) {
        await page.getByRole("button", { name: "Export" }).click();
        await page.getByRole("menuitem", { name: new RegExp(item) }).click();
        await expect(strip).toContainText(item === "Sheets with parts and cuts" ? ".dxf" : ".csv");
        const path = (await strip.innerText()).replace(/^Saved as /, "");
        expect(readFileSync(path, "utf8")).toMatch(what);
        await page.getByRole("button", { name: "Dismiss" }).click();
      }
    });

    test("work is still there after closing the window mid-edit", async () => {
      await a.page.getByLabel("Job name").fill("Hallway");
      await a.close();
      await a.start();
      await expect(a.page.getByRole("row", { name: /Hallway/ })).toBeVisible();
      await a.page.getByRole("row", { name: /Hallway/ }).click();
      await expect(a.page.getByLabel("Job name")).toHaveValue("Hallway");
      await expect(a.page.getByRole("tab", { name: "Plan" })).toHaveAttribute("aria-selected", "true");
    });
  });
