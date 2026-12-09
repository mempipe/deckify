---
status: in-progress
---

# Tables

## Problem

Pipeline 00002 draws a table as an HTML table that fills its frame, with the text of each cell. Nothing else the file states about the table is drawn. The fixtures hold 29 tables on 21 slides in 8 decks, and rendered PDFs of those decks show much more:

- **Fills.** Cells in 24 tables in 6 decks state their own fill. 18 tables in 5 decks name a table style, which colours the header row, banded rows and other parts. None of it is drawn, so header rows and banded rows are blank.
- **Borders.** Cells in 11 tables in 3 decks state their own borders, and table styles state more. Every cell is drawn with the same thin grey border.
- **Text.** Cell text is drawn at 18 px in one font, in every deck with a table. Runs in tables on 19 slides in 6 decks state their own size, bold, italic or colour. Cells in 15 tables in 3 decks anchor their text in the middle or at the bottom, and cells on 15 slides in 4 decks state their own margins.
- **Columns, rows and merged cells.** Every table states its column widths and row heights. The browser sizes the columns instead. Cells merged across columns or rows, on 9 slides in 2 decks, are drawn as separate cells, which shifts the rest of their row.

The 00002, 00003 and 00004 specs each list tables among the most visible differences left in the drawing. Issue #10 tracks them.

On 2026-12-09 the operator approved this intent.

## Proposed outcome

The outcome is true when:

- **Each table is drawn in its grid,** with the column widths and row heights it states and its merged cells merged.
- **Each cell is filled and bordered as its table style and its own properties state,** with the style's header, total, first and last column, and banded parts applied as the table turns them on.
- **Cell text is formatted as 00003 formats text in shapes, and placed as 00005 places it,** with the cell's margins and anchoring.
- **An edited deck draws as edited,** as in 00002.
- **The fixtures are looked at again,** and what still differs in tables is listed, most visible first.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- The operator and agents, who look at the engine's drawing.
- The later pipeline for Mempipe's original tab.

## Constraints

- **Tables only.** Effects such as shadows, vertical text and fonts the browser lacks (#13) wait.
- **Drawing does not change editing.** No command, shared fact, or reading rule changes.
- **Where the file format leaves how a table is drawn open, a rendered deck is the evidence.**
- **Do not copy implementation code from third-party renderers.** Dependencies must be compatible with this repository's source-available license.

## Open questions

- A table names its style by an ID. A file usually carries the definition of each style it uses, but 5 slides in 3 decks name the default style, Medium Style 2 - Accent 1, without its definition. The standard names built-in styles but does not define them. Should the engine carry a definition of that one style, or draw those tables with only the cells' own properties? A definition is in `opc-PB001-Input1.pptx`, a Microsoft test file under the MIT license, and in two public-domain fixture decks.
