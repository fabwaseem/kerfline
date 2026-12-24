// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { spawn } from "node:child_process";
import { resolve } from "node:path";
import { chromium } from "@playwright/test";

const root = resolve(".");
for (let n = 1; n <= 8; n++) {
  const t0 = Date.now();
  const c = spawn(`${root}/src-tauri/target/release/kerfline.exe`, {
    stdio: "ignore",
    env: {
      ...process.env,
      KERFLINE_DATA_DIR: `${root}/.fixtures/measure`,
      WEBVIEW2_USER_DATA_FOLDER: `${root}/.fixtures/webview-measure`,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9350",
    },
  });
  let b,
    ok = false;
  while (Date.now() - t0 < 10000 && !ok) {
    try {
      b = await chromium.connectOverCDP("http://127.0.0.1:9350", { timeout: 1500 });
      const p = b.contexts()[0].pages()[0];
      await p.waitForSelector("main", { timeout: 3000 });
      ok = true;
      const v = await p.evaluate(
        () => performance.timeOrigin + performance.getEntriesByName("first-contentful-paint")[0]?.startTime,
      );
      console.log(n, "first paint after", Math.round(v - t0), "ms, usable by", Date.now() - t0, "ms");
      const gone = new Promise((r) => c.once("exit", r));
      await p
        .getByRole("button", { name: "Close", exact: true })
        .last()
        .click()
        .catch(() => {});
      const k = setTimeout(() => {
        console.log("  did not close");
        c.kill();
      }, 5000);
      await gone;
      clearTimeout(k);
      await b.close().catch(() => {});
    } catch {
      await new Promise((r) => setTimeout(r, 40));
    }
  }
  if (!ok) {
    console.log(n, "NOT UP after 10 s");
    c.kill();
    await new Promise((r) => setTimeout(r, 1000));
  }
}
