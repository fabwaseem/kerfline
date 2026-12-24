# Guide

On macOS, read Cmd where this guide says Ctrl.

## Parts

Each line is one part: name, how many, length, width, material. Length runs along the grain.

- **Tab** goes to the next field and **Enter** to the next part. **Ctrl+D** copies from the line above.
- **Ctrl+V** pastes rows from a spreadsheet. Rows that cannot be read are named, and the others are kept.
- **Ctrl+I** imports a CSV file. You can correct what each column means.
- **Ctrl+T** adds a cabinet, wall unit, bookcase or drawer and makes its parts.
- The grain button says whether a part may be turned. The tape button marks the edges that get tape. The thickness of the tape is taken
  off the size to cut.
- Sizes can be written as `600`, `23 5/8` or `23.625`, depending on your unit.

**Ctrl+Z** undoes and **Ctrl+Y** (macOS: Shift+Cmd+Z) redoes.

## Stock room

Your sheets, boards and lengths, with price, saw cut, the strip trimmed off the edges, and how many you have. The **offcut rack** holds
pieces worth keeping. Kerfline uses them before it opens a new sheet.

## Plan

The plan appears while you type. It aims for one of four things: least waste, fewest sheets, lowest cost or easiest to cut. **Compare**
shows all four. **Look harder** searches for 30 seconds.

Every cut goes right through the piece, as a table saw or panel saw cuts. Press the play button to see the cuts in order.

To cut several jobs from shared sheets, tick them in **Jobs** and choose **Cut together**.

## At the saw

Press **F9**. The large number is the fence setting.

| Key | |
| --- | --- |
| Space | Cut made |
| Backspace | Take it back |
| Right, Left | Look at another cut |
| W | Something went wrong |
| Esc | Leave |

### When something goes wrong

1. Press **W** and say what happened: the cut is in the wrong place, or a piece is spoiled.
2. Kerfline shows the pieces that should now be on the bench. Mark spoiled ones, or give the size that is still good.
3. It answers whether you need another sheet, and offers two plans: one that saves the most wood and one that changes the least.
4. Write the numbers on the pieces and go on. **Undo** brings the old plan back.

You can also change the parts of a job that is half cut and choose **Plan the rest**.

### On a phone

**Export, Page for a phone at the saw** saves one file. Send it to your phone and open it there. It needs no network. Ticks on the phone stay on the
phone. It has been tested at the size of a phone, not on a real one.

## Costs, quotes and printing

**Costs** adds up stock, tape, hardware, labour, markup and tax. The quote for the client leaves your own costs out.

**Ctrl+P** prints diagrams, the parts list, labels, the quote and the shopping list. On Windows it prints directly. On macOS and Linux it
opens a PDF: print that at 100%, or the labels will not fit.

**Export** writes the parts list, cut list and shopping list as CSV, and the sheets as DXF.

## Backups

**Settings, Back up everything** writes one file. **Restore a backup** puts it back and keeps your present data in the data folder.
