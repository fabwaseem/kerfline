# Development

Kerfline needs Rust 1.92 or newer, Node 22 or newer and pnpm. Linux also needs the
[libraries for Tauri](https://v2.tauri.app/start/prerequisites/).

| Command | What it does |
| --- | --- |
| `pnpm install` | Fetches the packages |
| `pnpm tauri dev` | Runs the app, with Vite on port 1450 |
| `pnpm tauri build` | Makes the installers for your system |
| `pnpm test`, `pnpm typecheck`, `pnpm lint` | Check the page |
| `cargo test --workspace` in `src-tauri` | Tests the core, with thousands of random jobs |
| `cargo clippy --workspace --all-targets -- -D warnings` in `src-tauri` | Checks the Rust code |
| `node scripts/headers.mjs` | Checks the licence header of every source file; `--fix` adds it |
| `python scripts/notices.py` | Rewrites `THIRD-PARTY-NOTICES.txt`; stops at a licence that does not fit. Run it after changing packages |

`.cargo/config.toml` compiles one thing at a time to spare small computers. Use `cargo build -j 8` for more.

## Driving the real app

On Windows only, because it needs the debugging port of WebView2 (9350). Start `pnpm dev`, build with `cargo build -p kerfline` in `src-tauri`, then
run `pnpm e2e`. The tests keep their data in `.fixtures/` and print only to Microsoft Print to PDF. `GALLERY=1 pnpm e2e` also
photographs every screen and runs the accessibility rules on it.

## Checking plans a second time

```sh
KERFLINE_PLANS=plans.jsonl cargo test -p kerfline-core --test random_jobs
python scripts/check_plans.py plans.jsonl
```

This Python checker was written on its own and shares nothing with the app.

## Benchmarks

`cargo run --release -p kerfline-core --example bench -- fixed 1.5 4` runs the standard problems: `fixed` or `turn` for sheets and `bars` for
lengths, then seconds for each problem and how many to run at once.

The problem files are **not in this repository**, because the licence of one set could not be confirmed. Fetch them from their makers into
`.fixtures/bench`:

- 2DPackLib, set CLASS, University of Bologna: https://site.unibo.it/operations-research/en/research/2dpacklib
- OR-Library, `binpack1` to `binpack8`: https://people.brunel.ac.uk/~mastjjb/jeb/orlib/binpackinfo.html
