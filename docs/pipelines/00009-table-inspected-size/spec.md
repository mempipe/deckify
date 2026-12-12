# Table inspected size: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-11, approval: the operator approved the intent.
- 2026-12-11, the height: the intent asked, "PowerPoint shows a table's height after its rows grow to fit their text, and the engine does not measure text (#13). For the 29 tables PowerPoint wrote, the stated height is the height PowerPoint shows. For the 4 Google Slides tables, the stated height is 3,000,000 EMU, and the rows' stated heights sum to as much as 4% less than PowerPoint shows. Should the inspection report the stated height, the larger of the stated height and the rows' sum, or no height for a table?" The operator first asked to follow PowerPoint, or the standard where PowerPoint cannot be followed. Shown that the standard's reading is often far from what PowerPoint shows, the operator chose the larger of the stated height and the rows' sum. D1 records it.
- 2026-12-11, the check: the intent's outcome asks `scripts/powerpoint_check.py` to find no difference, but D1 leaves 2 heights short. The operator ruled that the check compares a table's height as a lower bound: it passes when PowerPoint's height is at least the inspection's.
- 2026-12-11, decisions: the operator approved D2.
- 2026-12-12, the height again: review found the standard's reading is the frame's stated size, not the rows' sum. Shown that, with the probes below, the operator kept D1.
- 2026-12-12, done: the operator confirmed the outcome.

## Size

### D1 — A table reads as wide as its columns, and as tall as the larger of its frame and its rows

The inspection reports a table's width as the sum of its `a:gridCol` widths. It reports its height as the larger of two:

- the height its frame states;
- the sum of its rows' stated heights, `a:tr/@h`.

**Why.** PowerPoint shows a table as wide as its columns, and as tall as its rows once they grow to fit their text. It ignores the size the frame states. A row never shows shorter than its stated `h`, and a row stating 0 grows to fit its text. When PowerPoint lays a table out and saves it, it writes the height the rows grew to into the frame. So the frame's height is exact where PowerPoint laid the table out. The rows' sum takes over where another program wrote a frame smaller than the grid.

**Where it is wrong.** PowerPoint keeps a stale frame when it saves a table it did not lay out. A frame taller than the table's rows then reads too tall, by as much as the frame overstates. A frame over rows that state 0 can read a little too tall too. No fixture holds either. Where the rows grew and the frame is smaller than the grid, the height reads short, as in the 2 Google Slides tables below.

Measuring text would make the rows' heights exact. #13 tracks it. Once text is measured, the frame's height should no longer count, since PowerPoint ignores it.

**What the standard says.** Ecma-376 Part 1 applies a graphic frame's transform "just as it would be for a shape or group shape" (§19.3.1.53). The transform's extents "shall dictate the size of the object as displayed (the result of any scaling to the original object)" (§20.1.7.3). The table's columns and rows give it its own width (§21.1.3.2) and height (§21.1.3.18), and nothing exempts a table from its frame. So by the standard a table shows at the size its frame states, scaled from its grid. It says nothing of rows growing to fit their text.

PowerPoint differs on both halves. It shows a table as wide as its columns and as tall as its grown rows, whatever the frame states. The engine follows PowerPoint on the width. On the height it follows PowerPoint as far as it can without measuring text.

The operator's first ruling above was given after being told that the standard's reading was the rows' sum. That was wrong: the standard's reading is the frame's stated size. Shown the corrected reading, the operator kept D1, because it matches what PowerPoint shows most often.

**The evidence, from 2026-12-11.** PowerPoint opened each fixture deck, and each of the 33 tables' frames was read back through AppleScript. The tolerance is 2,000 EMU.

| Height | Matches PowerPoint |
| --- | --- |
| The frame's | 29 of 33. The 4 that differ are the Google Slides tables, which state 3,000,000 EMU |
| The rows' sum | 22 of 33. Several PowerPoint-written tables state rows of 0 height and let them grow, so the sum is short by up to 100% |
| The larger of the two | 31 of 33 |

The 2 that differ are in `zenodo-5118798-google-slides.pptx`:

| Table | Columns | Rows' sum | PowerPoint shows |
| --- | --- | --- | --- |
| `slide:257/shape:2` | 7,239,000 | 4,191,000 | 7,239,000 by 4,358,310 |
| `slide:258/shape:2` | 7,239,000 | 3,810,000 | 7,239,000 by 3,962,100 |

Their rows grow to fit their text. The reported heights are 3.8% short.

The widths match PowerPoint on all 33.

**Probes of a frame PowerPoint ignores, from 2026-12-12.** Two reviewers patched the frame of `fixtures/generated/basic.pptx`'s table, whose 2 columns are 2,000,000 EMU and whose 2 rows state 370,000 EMU. PowerPoint opened each copy, and some were saved through it.

| Frame states | Rows state | PowerPoint shows | The inspection reads | PowerPoint's save |
| --- | --- | --- | --- | --- |
| 3,000,000 × 300,000 | 370,000 each | 4,000,000 × 740,000 | 4,000,000 × 740,000 | Not read |
| 4,000,000 × 900,000 | 370,000 each | 4,000,000 × 740,000 | 4,000,000 × 900,000 | Kept the frame |
| 6,000,000 × 2,000,000 | 370,000 each | 4,000,000 × 740,000 | 4,000,000 × 2,000,000 | Kept the frame |
| 3,000,000 × 3,000,000 | 370,000 each | 4,000,000 × 740,000 | 4,000,000 × 3,000,000 | Not read |
| 4,000,000 × 740,000 | 0 each | 4,000,000 × 731,520 | 4,000,000 × 740,000 | Kept the frame and the rows |
| 4,000,000 × 2,000,000 | 0 each | 4,000,000 × 731,520 | 4,000,000 × 2,000,000 | Kept the frame and the rows |

### D2 — The export leaves a half of a frame no command can set as the file states it

A table's size cannot be set (00001 D6), and D1 now reads it from the grid. The export used to write any frame value that read differently from the file. It would then have written the grid's size over every table's stated size on any edit to the slide. Now a value whose half is locked is left as the file states it. Only a table reads a locked half differently from its file, so nothing else changes.

PowerPoint ignores the stated size, so leaving it costs nothing. The PowerPoint check moved tables in the `frames` copies, and PowerPoint read each at the size the inspection reports.

## The check

### D3 — The PowerPoint check compares a table's width, and its height as a lower bound

Overturns: 00001 D11, for how the PowerPoint check compares a table. D11 compared a table's offset only.

This records the operator's 2026-12-11 ruling on the check, above.

`scripts/powerpoint_check.py` compares a table's offset and width as it compares any frame. It passes a table that PowerPoint shows taller than the inspection reads, as the operator ruled. It fails a table PowerPoint shows shorter, so a frame that reads too tall, as in the probes above, would fail it. No fixture has one.
