// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "@playwright/test";
import { App } from "./app";

/** The page as macOS and Linux get it. Only the page: it still runs in Windows' own browser part. */
test.describe
  .serial("the page on other systems", () => {
    let a: App;
    test.beforeAll(async () => {
      a = new App("systems");
      await a.start();
      await a.sample();
    });
    test.afterAll(() => a.close());

    const as = async (agent: string, mod: "Meta" | "Control") => {
      await a.page.addInitScript(
        (v) => Object.defineProperty(navigator, "userAgent", { get: () => v, configurable: true }),
        agent,
      );
      await a.page.reload();
      await a.page.getByRole("button", { name: /^Find or do/ }).waitFor();
      await a.page.keyboard.press(`${mod}+1`);
      await a.page
        .getByRole("row", { name: /kitchen/i })
        .first()
        .waitFor();
    };

    test("macOS: Cmd shortcuts, no drawn window buttons, pages open in a viewer", async () => {
      const { page } = a;
      await as("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15", "Meta");
      await expect(page.getByRole("button", { name: "Minimise" })).toHaveCount(0);
      await page.keyboard.press("Control+k");
      await expect(page.getByRole("dialog")).toHaveCount(0);
      await page.keyboard.press("Meta+k");
      await expect(page.getByRole("dialog")).toContainText("⌘N");
      await page.keyboard.press("Escape");
      await page
        .getByRole("row", { name: /kitchen/i })
        .first()
        .press("Enter");
      await page.getByRole("tab", { name: "Plan" }).waitFor();
      await page.keyboard.press("Meta+p");
      const print = page.getByRole("dialog", { name: "Print" });
      await expect(print.getByRole("combobox", { name: "Printer" })).toHaveCount(0);
      await print.getByRole("button", { name: "Open to print" }).click();
      await expect.poll(() => a.asked).toMatch(/to-print.*cutting plan\.pdf/);
      await expect(print).toHaveCount(0);
    });

    test("Linux: Ctrl shortcuts and the drawn window buttons", async () => {
      const { page } = a;
      await as("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15", "Control");
      await expect(page.getByRole("button", { name: "Minimise" })).toBeVisible();
      await page.keyboard.press("Control+k");
      await expect(page.getByRole("dialog")).toContainText("Ctrl+N");
      await page.keyboard.press("Escape");
    });
  });
