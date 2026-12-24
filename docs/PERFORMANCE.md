# Speed

Release build, 24 December 2026, AMD Ryzen 7 9800X3D, 62 GB of memory, Windows 11. **The PC was at 100% load from other programs
during every measurement**, so start-up times vary a lot. An idle PC should do better; an old laptop has not been tried.

| What | Budget | Measured |
| --- | --- | --- |
| From start to usable, 8 starts | 2 s | median 1.5 s, fastest 0.9 s, slowest 2.7 s |
| Window appears, 4 starts | 1 s | 0.13 to 0.58 s |
| Changing tabs | 100 ms | median 18 ms, worst 39 ms |
| Ticking a cut | 100 ms | 1 ms |
| Typing in a list of 5,000 lines | 100 ms | median 7 ms, worst 8 ms |
| Opening a job of 5,000 lines | 1 s | 0.33 s |
| Scrolling it | 16 ms a frame | median 8 ms, worst 10 ms |
| Replanning the kitchen from the bench, two ways | 5 s | 3.0 s, on purpose: the time is spent searching |
| Largest plan, 10,000 parts (test build) | asked for 3 s | 3.0 s |
| Memory when idle | 300 MB | **345 to 456 MB, over budget.** 7 MB is Kerfline; the rest is WebView2, Windows' browser part |
| Installer | 20 MB | 8.6 MB |

Not reached: memory. WebView2 takes most of it before Kerfline draws anything.

Repeat with `scripts/measure.ps1`, `node scripts/cold-start.mjs`, and `RELEASE=1 SPEED=1 npx playwright test`, one after the other.

## How good the plans are
Standard problems from research, run with the shipped search code. Fewer is better.

| Problems | Kerfline | Best published | Difference |
| --- | --- | --- | --- |
| 500 sheet problems, parts keep their direction, 1.5 s each | 7,265 sheets | 7,233 (GDRR) | 0.4% |
| The same, parts may turn, 1.5 s each | 7,015 sheets | 6,986 (GDRR) | 0.4% |
| 160 length problems, 1 s each | 21,321 bars | 21,252 (best known) | 0.3% |

For the first line other published methods reach 7,238 (HHTB), 7,275 (HHA), 7,281 (ENH), 7,311 (CHBP) and 7,325 (CFIH).
Published methods had their own time limits and computers, so this compares results, not speed. The figures come from the tables
in arXiv 2508.19306; the problems are 2DPackLib CLASS and OR-Library binpack 1 to 8.

## How sure the plans are
4,000 random jobs (132,848 cuts) and 6,000 random rescues (240,868 cuts) were sawn again by the checker in Rust and by a separate one
in Python. All could be cut, and every area added up exactly. Plans damaged on purpose were caught in all 17 ways tried.
