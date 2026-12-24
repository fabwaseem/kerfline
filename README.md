<p align="center"><img src="assets/logo.svg" width="112" alt=""></p>
<h1 align="center">Kerfline</h1>
<p align="center">Cut lists and cutting plans for woodworkers, with a way out when a cut goes wrong.</p>
<p align="center">
  <a href="https://github.com/fabwaseem/kerfline/actions/workflows/ci.yml"><img src="https://github.com/fabwaseem/kerfline/actions/workflows/ci.yml/badge.svg" alt="Checks"></a>
  <a href="https://github.com/fabwaseem/kerfline/releases"><img src="https://img.shields.io/github/v/release/fabwaseem/kerfline?include_prereleases" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/fabwaseem/kerfline" alt="Licence: AGPL-3.0"></a>
</p>

![A kitchen planned on plywood: the sheet with its parts and numbered cuts, and the list of cuts in order](docs/screenshots/plan.png)

## Why

A cut list program tells you how to cut a sheet. Then the fence slips, or a panel has a flaw, and the plan no longer matches the
wood in front of you. Kerfline plans the cuts, stays with you at the saw, and when something goes wrong it plans the rest of the job
from the pieces that are really on the bench.

It is free, works without a network and keeps your jobs on your own computer.

## What it does

**Replans from the bench.** Say which cut went wrong or which piece is spoiled. Kerfline works out whether you need another sheet and
gives you numbers to write on the wood.

![Pieces on the bench, one marked as spoiled, with the answer "No new sheet needed"](docs/screenshots/bench.png)

**Shows one cut at a time in the workshop.** Large figures for the fence, and a tick for each cut made. Offcuts worth keeping go to the
rack and are used first next time. There is also a page to take to the saw on a phone.

![Workshop mode: cut 8 of 22, rip at 304.5](docs/screenshots/workshop.png)

**Takes your parts as you have them.** Type them without the mouse, paste them from a spreadsheet, import a CSV file, or let a cabinet
template make them. Millimetres, or inches with fractions. Grain, edge tape, sheets and lengths.

![A parts list with sizes, material, grain and tape](docs/screenshots/parts.png)

**Works out the price.** Stock, tape, hardware, labour, markup and tax, a quote for the client and a shopping list.

![Costs of the kitchen and the quote](docs/screenshots/costs.png)

**Checks every plan.** A second, separate routine saws each plan on paper before you see it. A plan that cannot be cut is never
shown. On 500 standard problems from research the plans need 0.4% more sheets than the best published results; see
[Speed and quality](docs/PERFORMANCE.md).

## Download

Everything is on the [releases page](https://github.com/fabwaseem/kerfline/releases).

| System | File |
| --- | --- |
| Windows 10 and 11, 64-bit | `Kerfline_…_x64-setup.exe` |
| macOS 13.3 or newer, Apple silicon | `Kerfline_…_aarch64.dmg` |
| Linux, 64-bit | `.AppImage`, `.deb` or `.rpm` |

There is no build for Intel Macs yet, but you can [build it yourself](#build-it-yourself).

The files are not signed, so Windows and macOS warn about them. [Installing](docs/INSTALL.md) says what to expect and how to check a
download.

## First steps

1. Choose millimetres or inches, or look at the sample kitchen first.
2. Type a part: name, how many, length, width. Press Enter for the next one. The plan appears by itself.
3. Open **Stock room** to set your own sheets, prices and saw cut.
4. Press F9 at the saw and tick off the cuts. If one goes wrong, press W.

More in the [guide](docs/USER_GUIDE.md).

## Systems

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Planning, workshop, costs, import, export | yes | yes | yes |
| Printing | straight to any printer, in true size | opens a PDF to print from your viewer | opens a PDF to print from your viewer |
| Screen stays on in the workshop | yes | yes | yes, where the desktop allows it |
| Snap layouts on the maximise button | Windows 11 | no such thing | no such thing |
| How it was tested | in the real app | built and started by CI, not tried by a person | built and started by CI, not tried by a person |

This is a first release, and nobody but its maker has used it. It has not been tried by a professional cabinet maker, on paper, or
with a screen reader. Check the first sheet before you cut.

## Privacy

No account, no telemetry and no network calls. [More](docs/PRIVACY.md).

## Build it yourself

You need Rust, Node 22 or newer and pnpm, and on Linux the [libraries Tauri needs](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # run it
pnpm tauri build    # make an installer
```

See [Development](docs/DEVELOPMENT.md) and [Architecture](docs/ARCHITECTURE.md).

## Contributing

Reports from real workshops help most. See [Contributing](CONTRIBUTING.md), [Support](SUPPORT.md) and the [Roadmap](ROADMAP.md).

## Licence

Copyright (C) 2026 [Waseem Anjum](https://fabwaseem.com/).

Kerfline is free software under the GNU Affero General Public License, version 3 only. See [LICENSE](LICENSE). The software inside it
is listed with its licences in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
