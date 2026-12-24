// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { Option } from "@/components/ui/inputs";

const LIST: [string, string, RegExp][] = [
  ["EUR", "Euro", /-(DE|AT|FR|ES|IT|NL|BE|IE|PT|FI|GR|SK|SI|EE|LV|LT|LU|MT|CY|HR)$/i],
  ["USD", "US dollar", /-US$/i],
  ["GBP", "British pound", /-GB$/i],
  ["CAD", "Canadian dollar", /-CA$/i],
  ["AUD", "Australian dollar", /-AU$/i],
  ["NZD", "New Zealand dollar", /-NZ$/i],
  ["CHF", "Swiss franc", /-CH$/i],
  ["SEK", "Swedish krona", /-SE$/i],
  ["NOK", "Norwegian krone", /-NO$/i],
  ["DKK", "Danish krone", /-DK$/i],
  ["PLN", "Polish zloty", /-PL$/i],
  ["CZK", "Czech koruna", /-CZ$/i],
  ["ZAR", "South African rand", /-ZA$/i],
  ["INR", "Indian rupee", /-IN$/i],
  ["JPY", "Japanese yen", /-JP$/i],
];
export const CURRENCIES: Option[] = LIST.map(([value, name]) => ({ value, label: `${name} (${value})` }));
export const guessCurrency = (locale: string) => LIST.find(([, , r]) => r.test(locale))?.[0] ?? "USD";
