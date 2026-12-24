// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { expect, test } from "vitest";
import { money, readMoney } from "./format";

test("money", () => {
  expect(money(123456, "GBP")).toBe("£1,234.56");
  expect(money(1500, "JPY")).toMatch(/1,500$/);
  expect(readMoney("84,95", "EUR")).toBe(8495);
  expect(readMoney("€ 12.5", "EUR")).toBe(1250);
  expect(readMoney("", "EUR")).toBe(0);
  expect(readMoney("1500", "JPY")).toBe(1500);
  expect(readMoney("abc", "EUR")).toBeNull();
  expect(readMoney("-4", "EUR")).toBeNull();
});
