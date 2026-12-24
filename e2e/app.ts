// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { type ChildProcess, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { type Browser, chromium, type Page } from "@playwright/test";

const ROOT = resolve(import.meta.dirname, "..");
export const FIXTURES = join(ROOT, ".fixtures");

/** The real app on a data folder of its own. Stops only the process it started. */
export class App {
  readonly data: string;
  readonly saves: string;
  page!: Page;
  private child?: ChildProcess;
  private browser?: Browser;

  constructor(name: string, fresh = true) {
    const base = join(FIXTURES, "e2e", name);
    this.data = join(base, "data");
    this.saves = join(base, "saves");
    if (fresh) rmSync(base, { recursive: true, force: true });
    mkdirSync(this.data, { recursive: true });
    mkdirSync(this.saves, { recursive: true });
    this.answer({});
  }

  /** What the next file dialogs return: a file to open, and the folder to save in. */
  answer(a: { open?: string }) {
    writeFileSync(join(this.data, "desk.json"), JSON.stringify({ save: this.saves, ...a }));
  }
  /** Everything the app asked Windows to open. */
  get asked(): string {
    const f = join(this.data, "desk.log");
    return existsSync(f) ? readFileSync(f, "utf8") : "";
  }

  async start() {
    this.child = spawn(
      join(ROOT, `src-tauri/target/${process.env.RELEASE ? "release" : "debug"}/kerfline.exe`),
      {
        env: {
          ...process.env,
          KERFLINE_DATA_DIR: this.data,
          WEBVIEW2_USER_DATA_FOLDER: join(FIXTURES, "webview"),
          WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
            "--disable-features=CalculateNativeWinOcclusion --remote-debugging-port=9350",
        },
        stdio: "ignore",
      },
    );
    for (let i = 0; i < 80; i++) {
      try {
        this.browser = await chromium.connectOverCDP("http://127.0.0.1:9350", { timeout: 2000 });
        const p = this.browser.contexts()[0]?.pages()[0];
        if (p?.url().includes(process.env.RELEASE ? "tauri.localhost" : "1450")) {
          this.page = p;
          p.setDefaultTimeout(4000);
          await p.waitForSelector("main, [data-first], h2", { timeout: 15_000 });
          return this;
        }
        await this.browser.close();
      } catch {
        // Not up yet.
      }
      await new Promise((r) => setTimeout(r, 250));
    }
    throw new Error("The app did not open its debugging port.");
  }

  /** Close it the way a person does, so that what is unsaved gets saved. */
  async close() {
    const gone = new Promise((r) => this.child?.once("exit", r));
    await this.page
      .getByRole("button", { name: "Close", exact: true })
      .last()
      .click()
      .catch(() => {});
    const late = setTimeout(() => this.child?.kill(), 6000);
    await gone;
    clearTimeout(late);
    await this.browser?.close().catch(() => {});
  }

  invoke<T>(cmd: string, args: object = {}): Promise<T> {
    return this.page.evaluate(
      ([c, a]) =>
        (
          window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: object) => Promise<unknown> } }
        ).__TAURI_INTERNALS__.invoke(c as string, a as object),
      [cmd, args],
    ) as Promise<T>;
  }
  async sample() {
    await this.page.getByRole("button", { name: "Look at a sample kitchen first" }).click();
    await this.page.getByRole("tab", { name: "Plan" }).waitFor({ timeout: 12_000 });
  }
  async own(unit: "Millimetres" | "Inches and fractions" = "Millimetres") {
    await this.page.getByRole("radio", { name: unit }).click();
    await this.page.getByRole("button", { name: "Start a job" }).click();
    await this.page.getByRole("tab", { name: "Parts" }).waitFor();
  }
  async size(width: number, height: number, scale = 1) {
    const s = await this.page.context().newCDPSession(this.page);
    await s.send("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: scale,
      mobile: false,
    });
  }
  shot(name: string) {
    return this.page.screenshot({ path: join(FIXTURES, "shots", `${name}.png`), scale: "css" });
  }
}
