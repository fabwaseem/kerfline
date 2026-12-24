# Kerfline design

A workshop drawing pinned above a bench. The window frame is the plywood wall, the work surface is
drafting film, and the only bright colour is the blue of a snapped chalk line.

## Scene

Someone stands at a bench with sawdust on their hands, or sits at the office PC next to the shop with a
tape measure in one hand. Sizes must be readable at arm's length and typed without looking.
Light is for the day; dark is for a dim shop, where the sheet of wood stays the brightest thing on screen.

## Palette

| Token      | Light     | Dark      | Use                                                |
| ---------- | --------- | --------- | -------------------------------------------------- |
| `ply`      | `#dabf94` | `#3b2c20` | Window frame: title bar and job bar                |
| `ply-deep` | `#c5a273` | `#523d2b` | Hover and pressed on the frame                     |
| `film`     | `#eef0ed` | `#1c1b19` | Work surface, a cool grey-white so wood reads warm |
| `sheet`    | `#fbfcfa` | `#262522` | Tables, fields, dialogs                            |
| `graphite` | `#262523` | `#ece7dc` | Text                                               |
| `pencil`   | `#5d5b55` | `#aaa498` | Secondary text                                     |
| `rule`     | `#d3d5cf` | `#3c3a35` | Hairlines                                          |
| `chalk`    | `#1d5a9f` | `#8dbcec` | Cuts, primary action, selection, focus             |
| `red`      | `#a8331f` | `#f0917c` | Carpenter's red pencil: mistakes only              |
| `done`     | `#33683a` | `#92c795` | Ticked off                                         |

Chalk blue always means "a cut" or "what to do next". It is never decoration.

## Type

Chivo for words, Chivo Mono for sizes and nothing else. A number in mono is something you can set a fence
to. Scale: 12, 13 (body), 15, 20 px; workshop mode uses 28 to 96 px. Figures are tabular everywhere.

## Shape and spacing

- Square joints: 2 px radius on controls, 3 px on dialogs. No cards. Areas meet at hairlines.
- 4 px grid. Controls 28 px, table rows 32 px, bars 40 px.
- The **ply edge**, a 6 px strip of veneer layers, closes the frame where it meets the work surface and marks
  the current tab. It is the edge every cabinet maker sees each day.
- Icons: Lucide at 1.6 px stroke. Domain signs (grain, tape, cut direction) are drawn for the app.

## Signature

The sheet. Its grain is computed for each kind of wood, runs the way the real sheet's grain runs, and is
different on every sheet. Planned cuts lie on it as blue chalk lines. Press play and a saw line travels
through them in working order, leaving a real kerf, while finished parts brighten. Workshop mode is the same
drawing at the size of the wall, moved by hand, one cut at a time.

## The bench

When a cut goes wrong, the drawing gives way to the pieces themselves: apart, each with its own edge and shadow, no plan
lines. Each is a button. Spoiled wood is red-pencil hatching, the only large red area in the app. The answer is one
large sentence ("No new sheet needed"), then the numbers to write on the wood, in chalk blue on the pieces.

## Accessibility

- Every action works from the keyboard; pieces on the bench are read out with name, size and state.
- Drawings are images with a description, or hidden when text beside them says the same.
- Windows high contrast keeps the wood and draws everything else in system colours.
- Colour is never alone: spoiled is hatched and named, the best figure has a tick, a mistake has words.

## Motion

- 120 to 180 ms ease-out for menus and dialogs. Nothing moves on typing, tabs or ticking.
- The saw line is the one long movement, and it is always started by the user.
- `prefers-reduced-motion`: cuts appear whole, one per step, and nothing slides.

## Words

Names a woodworker uses: sheet, offcut, saw cut, rip, crosscut, tape, fence. "Saw cut" instead of "kerf" in
labels, because not everyone says kerf. Errors say what happened and what to do.
