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

- **Each part covers the ones before it,** in this order:
  1. the whole table;
  2. the row bands;
  3. the column bands;
  4. the first and last columns;
  5. the first and last rows;
  6. the corner cells.
- **A corner cell's part applies where its row and its column both apply.** The top-left part applies when the table turns on its first row and its first column.
- **A part covers only what it states.** A band that states no fill leaves the fill of the part under it.
- **Bands are counted after the header row and the first column.** With `firstRow` on, the second row is the first row band. The first and last rows, when on, take no row band, and the first and last columns take no column band. A header row still takes its column's band.
- **A cell's own properties cover every part.** That holds for its fill, its borders and its text runs.
- **A merged cell takes the parts of the place it starts at.**

**The evidence, from 2026-12-09.** A probe deck was made from `fixtures/generated/basic.pptx`. It defined a style whose 13 parts each state a different fill. PowerPoint rendered it to PDF through `scripts/render_compare.py`. Each table had four columns and five rows.

| What the table turned on | What the PDF showed |
| --- | --- |
| All six flags | Corner cells in their corner parts' fills. The first row and last row between them. The first and last columns between those. Inside, the columns banded and the rows not |
| `bandRow` and `bandCol` | Columns banded from the first column. No row bands showing |
| `firstRow`, `bandRow` and `bandCol` | The first row in its part. Below it, columns banded |
| `firstCol`, `lastCol`, `lastRow`, `bandRow` and `bandCol` | The bottom corners in their parts, the last row between them, then the columns. Inside, columns banded from the second column |

A second probe turned on the first and last rows and columns of a style with no corner parts. Each corner cell showed its row's fill, not its column's.

A third probe, on 2026-12-10, turned on `firstRow` and `bandCol` in a style whose header part stated bold text and no fill. The header cells showed their columns' band fills.

The engine's drawing of the same decks, rasterised in headless Chrome, shows the same fills in each cell.

### D3 — Each edge between cells takes one line

A cell states its left, top, right and bottom lines in `a:tcPr`, as `a:lnL`, `a:lnT`, `a:lnR` and `a:lnB`. A style part states its outer lines and the lines inside it, `a:insideH` and `a:insideV`. Two cells meet at each inner edge. Each side of the edge takes its cell's own line there, else the style's. On the style's side, the highest part that states a line there gives it. A part states its outer line at its own edge and its inside line elsewhere. The edge then takes one line:

1. **The side before the edge wins,** the side to its left or above it. It wins even with a thinner line. A line the cell before turns off, with `a:noFill`, leaves the edge empty.
2. **When both sides are the style's, the later part wins,** in D2's order. Within one level of that order, the second band is later than the first, the last column or row later than the first, and the corners run top left, top right, bottom left, bottom right.
3. **The side after wins only when the side before has nothing.** So on the table's left and top edges, a cell's own line covers its style's.
4. **Nothing.** A rendered PDF draws a black line one point wide.

An edge inside a merged cell is not drawn.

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
| On the table's left edge, the first cell's own line green, the style's left line grey | Green, in `zenodo-5118798-google-slides.pptx` slides 4 and 5 |

The last three rows are from 2026-12-10. The first two are from a probe rendered at 144 pixels an inch.

### D4 — A table is drawn in its grid, and its rows grow to fit their text

- **The table is drawn at its frame's offset, in its grid.** Each column is as wide as its `a:gridCol` states, and the frame's size is not used. The table cannot be resized, because the engine does not edit columns or rows (00001 D6), so a move is the only edit that changes where it is drawn.
- **Each row is at least as tall as its `a:tr` states.** A row whose text needs more room grows, and the rows below it move down. A row that states 0 is as tall as its text.
- **The table is an HTML table, and the browser lays it out,** as it lays out text in a shape (00002). The browser measures the text, so it grows rows as the text it draws needs. Drawing the cells as SVG rectangles would need the row heights before layout, and the engine does not measure text.
- **Each edge is drawn once.** Each cell draws the edges on its left and top as D3 resolves them. A cell at the table's right or bottom also draws those edges. Its other edges are `none`, which loses to any line in the browser's collapsed borders.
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

A probe deck made on 2026-12-10, rendered as in D2, showed three more differences. No fixture slide shows them:

- **A merged cell's top or left edge takes one line.** The engine draws the line it resolves at the cell's first column or row across the whole span. Under a cell merged across two columns, whose cells above stated red and green bottom lines, the PDF drew red and green segments, and the engine drew red across both.
- **A row merged across the table changes the last column.** Under a first row merged across three columns, with `firstCol` and `lastCol` on, the PDF gave the second row's last cell neither the last column's fill nor its right line. The engine gives it both. The merged row itself took the first column's fill and right line in both.
- **A merged row in the first column is outlined along its bottom.** In the same table, the PDF also drew the first column's right line under the merged row, over the second and third cells. The engine draws the thin black line of an edge nothing states there, as D3 says.

The same probe agreed with the engine on a cell merged down through two row bands, which took the first band's fill. It also set D2's and D3's rules on header bands, band lines and the cell after an edge.

A table in a group that doubles its children's size was drawn by its PDF at its grid's own size, at the group's offset, as the engine draws it.

Nothing D7 leaves out shows on a fixture slide. The diagonal lines the fixtures state are all turned off. The rows 00003, 00004, 00005 and 00006 list still hold, apart from tables.
