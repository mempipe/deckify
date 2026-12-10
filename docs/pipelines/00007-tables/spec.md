# Tables: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-09, approval: the operator approved the intent.
- 2026-12-09, the default style: the intent asked, "A table names its style by an ID. A file usually carries the definition of each style it uses, but 5 slides in 3 decks name the default style, Medium Style 2 - Accent 1, without its definition. The standard names built-in styles but does not define them. Should the engine carry a definition of that one style, or draw those tables with only the cells' own properties? A definition is in `opc-PB001-Input1.pptx`, a Microsoft test file under the MIT license, and in two public-domain fixture decks." The operator ruled that the engine carries the definition if its license allows that, and does not copy it otherwise.
- 2026-12-10, decisions: the operator approved D1 to D7.
- 2026-12-10, after review: the operator ruled on three findings.
  - Reword D2 and D3 to match what the probe showed. The code already did.
  - Follow PowerPoint where the cell after an edge states its own line and the style states one before it.
  - Check how PowerPoint frames a table, and outline the drawing to match.
- 2026-12-10, merged cells: the operator asked the engine to follow PowerPoint on the two merged-cell differences this spec still listed, and to add a fixture that shows them.
- 2026-12-10, merged cells: the operator approved the changes to D2, D3 and D4 that followed.
- 2026-12-10, the cell after an edge: the operator asked the engine to follow PowerPoint and not draw the cell after's own line on an edge inside the table.
- 2026-12-10, done: the operator confirmed the outcome.

## Styles

### D1 — The engine carries the default style's definition

`crates/deckify-engine/tables/tableStyles.xml` is the `ppt/tableStyles.xml` part of `opc-PB001-Input1.pptx`, copied unchanged. It defines Medium Style 2 - Accent 1, `{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}`. `tables/MIT-LICENSE.md` beside it records where it came from, the part's SHA-256, and the MIT license.

The license check the operator asked for:

- The deck comes from Microsoft's Open-Xml-PowerTools test files, which Microsoft publishes under the MIT license.
- The MIT license allows anyone to copy, modify and distribute the files, if the copyright notice and the license go with every copy.
- So the definition may be carried, with its notice.

How the engine uses it:

- **A style the deck defines is used first.** The carried definition draws a table only when the deck names that ID and does not define it.
- **The definition is the one the fixtures hold.** Four fixture decks define the style: `opc-PB001-Input1.pptx`, `opc-PB001-Input3.pptx`, `zenodo-4989106-merged-tables.pptx` and `zenodo-19727840-ink.pptx`. Their definitions are the same apart from the style's name, which is in German in the last.
- **Other built-in styles are not carried.** No fixture names another without defining it. A table that names an ID nobody defines is drawn with no style.

Shipping the notice with a distributed binary is tracked in #16.

### D2 — A cell takes the parts of its table's style in a fixed order

A table style states its parts: the whole table, two row bands, two column bands, the first and last columns, the first and last rows, and the four corner cells. A table turns parts on with `a:tblPr`'s `firstRow`, `lastRow`, `firstCol`, `lastCol`, `bandRow` and `bandCol`. The whole table's part always applies.

- **Each part covers the ones before it,** in the order the schema lists them:
  1. the whole table;
  2. the first row band, then the second;
  3. the first column band, then the second;
  4. the last column, then the first;
  5. the last row;
  6. the bottom-right corner, then the bottom-left;
  7. the first row;
  8. the top-right corner, then the top-left.
- **A corner cell's part applies where its row and its column both apply.** The top-left part applies when the table turns on its first row and its first column.
- **A part covers only what it states.** A band that states no fill leaves the fill of the part under it.
- **Bands are counted after the header row and the first column.** With `firstRow` on, the second row is the first row band. The first and last rows, when on, take no row band, and the first and last columns take no column band. A header row still takes its column's band.
- **A cell's own properties cover every part.** That holds for its fill, its borders and its text runs.
- **A merged cell takes the first and last rows and columns it reaches,** and the corners they make. It takes the bands of the row and column it starts in.

The order and the merged cell's parts changed on 2026-12-10, to follow PowerPoint as the operator asked. Before, the first column and row came before the last, the corners came after every row and column, and a merged cell took only the parts of the place it starts at. The new order differs from the old only between a first and a last part, and between corners. Such parts meet in one cell only through a merge, or in a table one row or column wide. They meet across an edge, where D3 lets the later part win, only through a merge, or in a table two rows or columns wide. No fixture drawing changed.

**The evidence, from 2026-12-09.** A probe deck was made from `fixtures/generated/basic.pptx`. It defined a style whose 13 parts each state a different fill. PowerPoint rendered it to PDF through `scripts/render_compare.py`. Each table had four columns and five rows.

| What the table turned on | What the PDF showed |
| --- | --- |
| All six flags | Corner cells in their corner parts' fills. The first row and last row between them. The first and last columns between those. Inside, the columns banded and the rows not |
| `bandRow` and `bandCol` | Columns banded from the first column. No row bands showing |
| `firstRow`, `bandRow` and `bandCol` | The first row in its part. Below it, columns banded |
| `firstCol`, `lastCol`, `lastRow`, `bandRow` and `bandCol` | The bottom corners in their parts, the last row between them, then the columns. Inside, columns banded from the second column |

A second probe turned on the first and last rows and columns of a style with no corner parts. Each corner cell showed its row's fill, not its column's.

A third probe, on 2026-12-10, turned on `firstRow` and `bandCol` in a style whose header part stated bold text and no fill. The header cells showed their columns' band fills.

Probes on 2026-12-10 merged cells in tables of three and four columns. Each part stated a fill of its own:

| What the table merged | What the PDF showed |
| --- | --- |
| The first row across all three columns, with `firstCol` and `lastCol` on | The first column's fill, and the last column's left line on the row's left edge |
| A cell across the second and third columns, with `lastCol` on | The last column's fill |
| A cell down the second and third rows, with `lastRow` on | The last row's fill |
| A cell down all three rows, with `firstRow` and `lastRow` on | The first row's fill, and the last row's top line on the table's top edge |
| The first row's second and third cells, with `firstRow`, `firstCol` and `lastCol` on | The top-right corner's fill |
| The whole first row, with the same flags | The top-left corner's fill |
| A cell down from the second row into the third, with `bandRow` on | No band fill, as in the second row. The third row's cells showed the first band's fill |
| A cell that starts in a first band column and is merged into the last column, with `bandCol` and `lastCol` on and the last column stating no fill | No band fill |
| A cell that starts in a first band row and is merged down into the last row, with `bandRow` and `lastRow` on and the last row stating no fill | No band fill |

**A probe must write a style's parts and lines in the schema's order.** PowerPoint drops a part or a line that comes out of that order. A probe that wrote the first column's part before the last column's showed no last column at all. One that wrote a band's right line after its top and bottom lines showed no right line. Decks that PowerPoint and Google Slides write keep the order.

The engine's drawing of the same decks, rasterised in headless Chrome, shows the same fills in each cell.

### D3 — Each edge between cells takes one line

A cell states its left, top, right and bottom lines in `a:tcPr`, as `a:lnL`, `a:lnT`, `a:lnR` and `a:lnB`. A style part states its outer lines and the lines inside it, `a:insideH` and `a:insideV`. Two cells meet at each inner edge. Each side of the edge takes its cell's own line there, else the style's. On the style's side, the highest part that states a line there gives it. Which of the part's lines that is depends on the cell across the edge:

- **The cell across is in the same part.** The part gives its inside line.
- **There is no cell across.** On the table's own edge, the part gives the outer line on that side.
- **The cell across is not in the part.** Most parts give the outer line on that side. The first and last rows and columns give the outer line that faces the rest of the table, whichever way the edge runs:
  - the first column its right line;
  - the last column its left line;
  - the first row its bottom line;
  - the last row its top line.

  This shows where a merged cell reaches past its part's row or column. A first row merged across the table takes the first column's part, and the first column's right line runs along its bottom.

The edge then takes one line:

1. **The side before the edge wins,** the side to its left or above it. It wins even with a thinner line. A line the cell before turns off, with `a:noFill`, leaves the edge empty.
2. **When both sides are the style's, the later part wins,** in D2's order.
3. **The side after wins only when the side before has nothing.** On the table's left and top edges, no cell comes before, and a cell's own line covers its style's. On an edge inside the table, the cell after's own line is never drawn. Only its style's line can win there.
4. **Nothing.** A rendered PDF draws a black line one point wide.

Each row or column along a merged cell's side is an edge of its own, so one side can take several lines. An edge inside a merged cell is not drawn.

The lines across from a cell in another part, and the edges along a merged cell's side, changed on 2026-12-10, to follow PowerPoint as the operator asked. Before, a part gave its outer line only along its own row or column, and a merged cell's side took the line of its first row or column. In a table without merged cells, the cell across an edge is in another part exactly where the old rule gave the outer line, so no fixture drawing changed.

Step 3 changed on 2026-12-10 too, as the operator asked. Before, the cell after's own line won an edge inside the table when nothing came before it. No fixture drawing changed, because the fixtures' decks write such a line on both cells.

**The evidence, from 2026-12-09.** Probe decks were rendered as in D2, then rasterised at 288 pixels an inch, so 4 pixels to a point.

| What the cells or style stated | What the PDF drew |
| --- | --- |
| Left cell's right 2 pt green, right cell's left 6 pt magenta | 2 pt green |
| Left cell's right 2 pt green, right cell's left 2 pt magenta | Green |
| Left cell's right off, right cell's left 2 pt magenta | No line |
| Left cell's right 6 pt magenta, right cell's left off | Magenta, 24 pixels wide |
| Top cell's bottom 2 pt green, bottom cell's top 6 pt magenta | Green |
| Top cell's bottom 6 pt magenta, bottom cell's top 2 pt green | Magenta |
| Style inside line 3 pt black, a cell's own right 1 pt green | Green |
| The whole table's inside line 3 pt orange, the first row band's top 2 pt cyan | Cyan above each first-band row, orange above each second-band row |
| A cell's bottom off, over a cell whose style top is 3 pt orange | No line |
| Nothing stated, in a table with or without a style | Black, 4 pixels wide |
| The first column band's left and right lines 2 pt red, the second's 5 pt blue | Blue on each edge between the bands, with either band before it |
| The whole table's inside line 6 pt black, the right cell's own left line 1 pt green | Black, 6 pt |
| The whole table's inside line 1 pt red, the right cell's own left line 6 pt green | Red, 1 pt |
| No line before the edge, the right cell's own left line or the lower cell's own top line 6 pt green, with a style stating no lines or no style | Black, 1 pt |
| On the table's left edge, the first cell's own line green, the style's left line grey | Green, in `zenodo-5118798-google-slides.pptx` slides 4 and 5 |

The last five rows are from 2026-12-10. The first two are from a probe rendered at 144 pixels an inch.

Probes on 2026-12-10 drew these. Their styles' lines were 4 points wide:

| What the cells or style stated | What the PDF drew |
| --- | --- |
| Two cells with red and green bottom lines, over a cell merged across both | Red under the first, green under the second |
| The first row merged across three columns. The first column's right line green, bottom line blue and inside line orange | Orange under the merged row in the first column, green under it in the others, and green on its right |
| The second row merged across three columns, in the same style | Green over and under it in the second and third columns, orange in the first |
| A cell merged two down and two across from the top left, beside the last column, whose left line is magenta | Green on its right |
| A header cell merged down two rows. The first row's bottom line green, inside line orange | Orange beside it in the first row, green beside it in the second row and under it |
| A cell merged two by two from the top left, with `firstRow` and `firstCol` on. The first row's bottom line green, the first column's right line red | Red on its right in the first row, green on its right in the second row and under it |
| A first column band's cell merged across into a second band column. The first band's bottom line orange, and no inside line | Orange under it beneath the second band's column, nothing beneath its own |
| A first row band's cell merged down into a second band row. The first band's left line red, right line orange | Red and orange on its sides beside the second band's cells |
| A cell merged across into the last column, whose left line is magenta, in `fixtures/generated/tables.pptx` with 3-point lines | Magenta over and under it beside the middle column's cells |

### D4 — A table is drawn in its grid, and its rows grow to fit their text

- **The table is drawn at its frame's offset, in its grid.** Each column is as wide as its `a:gridCol` states, and the frame's size is not used. The table cannot be resized, because the engine does not edit columns or rows (00001 D6), so a move is the only edit that changes where it is drawn.
- **Each row is at least as tall as its `a:tr` states.** A row whose text needs more room grows, and the rows below it move down. A row that states 0 is as tall as its text.
- **The table is an HTML table, and the browser lays it out,** as it lays out text in a shape (00002). The browser measures the text, so it grows rows as the text it draws needs. Drawing the cells as SVG rectangles would need the row heights before layout, and the engine does not measure text.
- **Each edge is drawn once.** Each cell draws the edges on its left and top as D3 resolves them. A cell at the table's right or bottom also draws those edges. Its other edges are `none`, which loses to any line in the browser's collapsed borders.
- **A side whose edges take several lines is left to the cells beside it.** A CSS border draws one line along a cell's whole side, and the browser gives an edge to the wider of two lines. So where a merged cell's left or top takes several lines, it draws `none`, and the cells before it draw their right or bottom. They do that only when each of them takes one line along its side. Where the cells on both sides take several lines, the cell after draws its first line along its whole side. No fixture or probe merges cells that way.
- **The table's own fill is drawn behind its cells.** That fill is `a:tblPr`'s, else the style's `a:tblBg`.
- **The dashed outline of a slide's table is drawn around the table as laid out,** not at its stated frame. PowerPoint reports a table's shape at its grid's width and its grown rows' height. Only the browser knows that height, so the outline is a CSS outline on the HTML table.

**The evidence, from 2026-12-09.** In the probe deck of D2:

- A table whose frame was 1,000,000 by 300,000 EMU was drawn at its grid's 3,600,000 by 700,000. Its yellow table fill showed behind its cells, and a cell's own blue fill covered it.
- Rows stating 300,000 EMU grew to fit 18-point text. A row stating 0 grew to fit eight lines.
- `zenodo-5118798-google-slides.pptx` states a frame of 3,000,000 EMU for tables whose grids are 7,239,000 to 8,809,475 EMU wide. Its PDF draws them at their grids. This is the frame [issue 5](https://github.com/mempipe/deckify/issues/5) is about.
- On 2026-12-10, PowerPoint opened that deck and reported the shape of slide 2's table as 570 by 343.17 points. Its frame states 236.22 by 236.22, and its rows state 330 points in all.

### D5 — Merged cells

A cell spans the columns and rows its `gridSpan` and `rowSpan` state. The cells it covers state `hMerge` or `vMerge` and are not drawn, so their fills and text do not show. A span that runs past the table's grid is cut at its edge.

**The evidence, from 2026-12-09.** In the probe deck of D2, a table merged two cells across, two down, and two by two. Each covered cell stated a green fill. The PDF showed each merged cell whole, in its starting cell's red, and no green.

## Text

### D6 — Cell text takes the master's other style and the table's defaults

For a paragraph at list level L, a cell's text takes properties nearest first:

1. The paragraph's own properties and the cell's own list style, as text in a shape does (00003 D2).
2. **The style's parts,** in `a:tcTxStyle`: bold, italic, a font or a theme font, and a colour. They cover one another as their fills do (D2).
3. **The table's defaults:** the theme's minor font and the `tx1` colour.
4. **The master's other style** at level L. That gives size, bold, alignment and the other properties it states. Its font and colour are covered by the table's defaults.
5. **What nothing states:** 18 points.

A run's own properties cover all of these. A run that states `b="0"` in a bold part is not bold.

- **Cell text does not take the presentation's default text style.** Text in a shape outside a placeholder takes that style and not the master's other style (00003 D2). A table cell is the other way round.
- **A cell's text sits by `a:tcPr`.** Its margins are `marL`, `marT`, `marR` and `marB`, with the same defaults as a shape's insets. It is anchored at the top, middle or bottom by `anchor`. The cell's `a:bodyPr` is not read.
- **Paragraphs are drawn as in a shape** (00003, 00005 D8): bullets, alignment, spacing and runs.

**The evidence, from 2026-12-09.** Probe decks were rendered as in D2.

| What the probe stated | What the PDF showed |
| --- | --- |
| Master's other style 28 pt, bold, centred, purple, Courier New. Presentation default 14 pt, green, right-aligned | Cells with no style, with the default style and with a style stating only a fill: 28 pt, bold, centred, black or the style's colour, in the theme's minor font. A text box: 14 pt green |
| The same, with the master's other style empty and the presentation default also bold | Cells: 18 pt, not bold, left-aligned. A text box: 14 pt bold green |
| A run stating 10 pt, under the 28 pt other style | 10 pt |
| A style whose whole-table part stated bold, red and Courier New, and whose header part stated not bold, italic, blue and the major font | Body text bold red Courier New. Header text italic blue, not bold. A run stating `b="0"` showed red and not bold |
| A cell stating `anchor="ctr"`, another `anchor="b"`, margins of 0 and of half an inch | The text in the middle, at the bottom, and moved by the margins |

`zenodo-5118798-google-slides.pptx` states 14 pt in both its presentation default and its master's other style, and nothing in its cells. Its PDF draws the cells at 14 points. A copy raising only the other style to 28 points grew the rows. A copy raising only the presentation default changed nothing.

Not tested: whether a part's bold covers the other style's bold, as the order above has it.

## What waits

### D7 — What this build does not draw

Each of these is left out because no fixture needs it, or because its effect is small.

- **Diagonal lines,** `a:lnTlToBr` and `a:lnBlToTr`. They are stated in 3 decks, and every one is `a:noFill`.
- **A cell's picture fill.** A path gradient is drawn in its first colour. A linear gradient is drawn as a CSS gradient. One fixture deck has a gradient cell, in 2 cells.
- **Dashes.** A dashed or dotted line is drawn as CSS `dashed` or `dotted`, not at its preset's lengths. Compound lines are drawn single.
- **Vertical text in a cell,** `vert` on `a:tcPr`. No fixture states it.
- **A table style defined in the table itself,** `a:tableStyle`. No fixture holds one.
- **Cell 3-D, table effects, and right-to-left tables.**
- **Other built-in styles,** as D1 says.

## What still differs in tables

The fixtures were looked at again on 2026-12-09, after this build. `scripts/render_compare.py` compared 24 decks with slides, and none failed. The 21 slides with a table, in 8 decks, were looked at beside their PDF pages. Their grids, merged cells, fills, bands and borders agree with the PDFs to the eye. Cell text is the size the PDFs show, after D6's correction. What still differs, most visible first:

| Difference | Slides | Decks | Cause |
| --- | --- | --- | --- |
| Rows are taller where the cell text's font is missing. Each table on `zenodo-4989106-merged-tables.pptx` slide 1 is about 11% taller: rows about 14.5 points apart against 13 in the PDF | At least 9 | 1 | Fonts the browser lacks (#13). The runs name Calibri and fall back to another font, so each line mixes two fonts' baselines. With one font throughout, the rows were 13.5 points apart |
| Some cell text wraps where the PDF's does not. Examples are "add-ons" and "PDF & often web-based" in `zenodo-5118798-google-slides.pptx`, "17.2 ± 1.3" in `zenodo-5007775-ole-figures.pptx`, and "IQ=77 to 89" in `zenodo-904801-vertical-text.pptx` | 4 | 3 | Not measured. In the first deck the text is Arial in both drawings |
| Rows are a little taller when the font is present. `zenodo-5118798-google-slides.pptx` slide 2 draws rows 32.4 points apart against 31.2 in the PDF | Most slides with a table | | Probably that lines are 1.2 times the text size, not the font's own line spacing, as in shapes. Not confirmed |

Merged cells now meet the lines and parts around them as the PDFs draw them, by D2, D3 and D4. `fixtures/generated/tables.pptx` shows each case, and its PDF and the engine's drawing agree on every line and fill. The probe tables of D2 and D3 agree too. An earlier probe seemed to show that a first row merged across the table took the last column's part away from the rows below. It did not: that probe wrote the last column's part out of the schema's order, and PowerPoint dropped it.

On an edge inside the table, the engine no longer draws the cell after's own left or top line, as D3's step 3 states. The probe tables of D3 agree.

Not tested:

- the crossing merges D4 leaves to the cell after;
- an edge inside the table where the cell after states its own line and its style states another, with nothing before it. The engine draws the style's line.

A table in a group that doubles its children's size was drawn by its PDF at its grid's own size, at the group's offset, as the engine draws it.

Nothing D7 leaves out shows on a fixture slide. The diagonal lines the fixtures state are all turned off. The rows 00003, 00004, 00005 and 00006 list still hold, apart from tables.
