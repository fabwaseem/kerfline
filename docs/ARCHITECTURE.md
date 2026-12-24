# Architecture

Kerfline is a [Tauri](https://tauri.app) app: a core in Rust, a page in React, and the browser part of the system to draw it.

| Folder | What is there |
| --- | --- |
| `src-tauri/core` | Everything about cutting. No window, no database, no network |
| `src-tauri/src` | Storage, files, printing and the commands the page may call |
| `src` | The page |
| `e2e` | Tests that drive the real app on Windows |
| `scripts` | Checks and tools |

## The core

- `units.rs` reads and writes sizes. A size is a whole number of nanometres, so 1/64 inch and 0.1 mm are both exact. Money is whole cents.
- `plan.rs` turns a job into requests, one for each material, and shares out the time.
- `solve.rs` searches guillotine cuts for sheets; `bars.rs` does lengths.
- `rescue.rs` works out what lies on the bench after some of the cuts, and plans the rest from it.
- `check.rs` takes a finished plan and saws it on paper: each cut must go right through a piece that exists, each part must come out with its
  exact size, grain and number, and the areas must add up. **It shares no code with the search.** A plan that fails is not shown or saved.
- `costs.rs`, `table.rs` (paste and CSV), `export.rs` (CSV, DXF, phone page) and `pdf/` do what their names say.

## The app

- `commands.rs` is the whole list of what the page can ask for. The page has no permission for files, a shell or the network. Files are chosen
  in the system's own dialogs, opened by Rust.
- `db.rs` keeps SQLite. Each workspace is a folder, and restoring a backup makes a new one beside the old.
- `desk.rs` holds everything that touches the system, behind one trait. In debug builds, tests swap it for one that answers dialogs from a
  file, so that nothing is really opened.
- `print/` reaches Windows printers through GDI. Elsewhere the PDF opens in the system's viewer.
- `snap.rs` gives the drawn maximise button the snap layouts of Windows 11.

`src/lib/bindings.ts` is written by `cargo test export_bindings` from the Rust types. Do not edit it.

## The page

One store (`src/lib/store.ts`) holds the open job and saves it a quarter of a second after the last change. `src/lib/os.ts` knows which system
it is, for Cmd or Ctrl and the window buttons. Colours, type and wording are described in [Design](DESIGN.md).
