# Table inspected size: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-11, approval: the operator approved the intent.
- 2026-12-11, the height: the intent asked, "PowerPoint shows a table's height after its rows grow to fit their text, and the engine does not measure text (#13). For the 29 tables PowerPoint wrote, the stated height is the height PowerPoint shows. For the 4 Google Slides tables, the stated height is 3,000,000 EMU, and the rows' stated heights sum to as much as 4% less than PowerPoint shows. Should the inspection report the stated height, the larger of the stated height and the rows' sum, or no height for a table?" The operator first asked to follow PowerPoint, or the standard where PowerPoint cannot be followed. Shown that the standard's reading is often far from what PowerPoint shows, the operator chose the larger of the stated height and the rows' sum. D1 records it.
- 2026-12-11, the check: the intent's outcome asks `scripts/powerpoint_check.py` to find no difference, but D1 leaves 2 heights short. The operator ruled that the check compares a table's height as a lower bound: it passes when PowerPoint's height is at least the inspection's.
- 2026-12-11, decisions: the operator approved D2.

## Size

### D1 — A table reads as wide as its columns, and as tall as the larger of its frame and its rows

The inspection reports a table's width as the sum of its `a:gridCol` widths. It reports its height as the larger of two:

- the height its frame states;
- the sum of its rows' stated heights, `a:tr/@h`.

**Why.** PowerPoint shows a table as wide as its columns, and as tall as its rows once they grow to fit their text. Rows only grow, so the rows' stated heights are the least the height can be. PowerPoint writes the height they grew to into the frame when it saves. So the frame's height is exact for a deck PowerPoint wrote. The rows' sum takes over where another program wrote a frame smaller than the grid.

Measuring text would make every height exact. #13 tracks it.

**What the standard says.** Ecma-376 Part 1 gives each column its width (§21.1.3.2) and each row its height: `h` "Defines the height of the row in the table" (§21.1.3.18). It says nothing of rows growing to fit their text. It says nothing that sizes a table from its graphic frame (§19.3.1.53). So by the standard a table is as wide as its columns and as tall as its rows. PowerPoint agrees on the width. On the height it differs, because its rows grow.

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

### D2 — The export leaves a half of a frame no command can set as the file states it

A table's size cannot be set (00001 D6), and D1 now reads it from the grid. The export used to write any frame value that read differently from the file. It would then have written the grid's size over every table's stated size on any edit to the slide. Now a value whose half is locked is left as the file states it. Only a table reads a locked half differently from its file, so nothing else changes.

PowerPoint ignores the stated size, so leaving it costs nothing. The PowerPoint check moved tables in the `frames` copies, and PowerPoint read each at the size the inspection reports.
