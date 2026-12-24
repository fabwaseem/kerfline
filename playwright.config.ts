// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { defineConfig } from "@playwright/test";

/** Drives the real debug app over its debugging port. One app, one worker. */
export default defineConfig({
  testDir: "e2e",
  testMatch: process.env.GALLERY ? "*.gallery.ts" : process.env.SPEED ? "*.speed.ts" : "*.spec.ts",
  workers: 1,
  timeout: process.env.GALLERY ? 120_000 : 45_000,
  expect: { timeout: 5_000 },
  reporter: [["list"]],
  outputDir: "test-results",
  webServer: {
    command: "pnpm dev",
    url: "http://localhost:1450",
    reuseExistingServer: true,
    timeout: 60_000,
  },
});
