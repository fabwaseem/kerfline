// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Checks that every hand-written source file names its licence. `--fix` adds what is missing.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { extname, join, relative, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..");
const LINES = ["SPDX-License-Identifier: AGPL-3.0-only", "Copyright (C) 2026 Waseem Anjum"];
const STYLE = {
  ".rs": (l) => `// ${l}`,
  ".ts": (l) => `// ${l}`,
  ".tsx": (l) => `// ${l}`,
  ".mjs": (l) => `// ${l}`,
  ".css": (l) => `/* ${l} */`,
  ".py": (l) => `# ${l}`,
  ".ps1": (l) => `# ${l}`,
};
const SKIP = new Set([
  "node_modules",
  "target",
  "dist",
  "release",
  "gen",
  "test-results",
  "playwright-report",
]);
/** Written by a program. */
const GENERATED = new Set(["src/lib/bindings.ts"]);

function* files(dir) {
  for (const f of readdirSync(dir, { withFileTypes: true })) {
    if (f.name.startsWith(".") || SKIP.has(f.name)) continue;
    const p = join(dir, f.name);
    if (f.isDirectory()) yield* files(p);
    else if (STYLE[extname(f.name)]) yield p;
  }
}

const fix = process.argv.includes("--fix");
const missing = [];
let seen = 0;
for (const p of files(ROOT)) {
  const name = relative(ROOT, p).replaceAll("\\", "/");
  if (GENERATED.has(name)) continue;
  seen++;
  const text = readFileSync(p, "utf8");
  const head = LINES.map(STYLE[extname(p)]).join("\n");
  const [, shebang, rest] = text.match(/^(#!(?!\[).*\n)?([\s\S]*)$/);
  if (rest.replaceAll("\r\n", "\n").startsWith(`${head}\n`)) continue;
  missing.push(name);
  if (fix) writeFileSync(p, `${shebang ?? ""}${head}\n\n${rest}`);
}
if (missing.length && !fix) {
  console.error(`No licence header in:\n  ${missing.join("\n  ")}\nRun: node scripts/headers.mjs --fix`);
  process.exit(1);
}
console.log(
  `${seen} source files${fix ? `, ${missing.length} given a header` : ", all with a licence header"}.`,
);
