# Tables: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Carry the default style's definition with its license** (D1). `tables/tableStyles.xml` and `tables/MIT-LICENSE.md`. A deck's own definitions are read first. Done.
2. **Read each table's grid, flags, style and cells** into `table.rs`: spans, merges, fills, borders, margins, anchoring and text. Done.
3. **Resolve each cell's parts, fill, edges and text** (D2, D3, D6). Done.
4. **Draw the table as an HTML table in its grid,** with each edge drawn once and its rows growing to fit (D4, D5). Done.
5. **Check each rule against rendered probe decks,** and fix what differs. Done.
6. **Look at every fixture again,** and list what still differs. This found that cell text takes the master's other style. D6 and the engine were corrected, and the fixtures compared again. Done.
7. **Settle what review found against PowerPoint.** A probe deck set the band lines, header bands and the cell after an edge. The edge order and the table's outline were changed to follow PowerPoint, as the operator ruled. Done.
8. **Follow PowerPoint where merged cells meet the lines and parts around them,** as the operator asked. Probe decks set the rules in D2, D3 and D4. `fixtures/generated/tables.pptx` shows each case. Done.
9. **Stop drawing the cell after's own line on an edge inside the table,** as the operator asked (D3, step 3). Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The comparison needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| Each table is drawn in its grid, with its merged cells merged | `tests/render.rs`: `a_table_is_drawn_in_its_grid_with_its_merged_cells`, which also checks that the table is outlined as laid out. The `table.rs` unit test of merged cells. The probe decks of D4 and D5 |
| Merged cells meet the lines and parts around them as a rendered PDF draws them | `merged_cells_meet_the_lines_and_parts_around_them_as_a_rendered_pdf_draws_them`, on `fixtures/generated/tables.pptx`. The `table.rs` unit tests of a merged cell's parts, the line facing the table, and a side left to the cells beside it. `python3 scripts/render_compare.py` on that deck on 2026-12-10, and the probe decks of D2 and D3 |
| Each cell is filled and bordered as its style and its own properties state | `a_table_takes_its_style_and_a_cell_its_own_properties` and `an_edge_nothing_states_is_a_thin_black_line`. The `table.rs` unit tests of bands, fill precedence, own edges, style edges, the style over the cell after an edge, the cell after's own line left undrawn inside the table, and the carried style. The probe decks of D2 and D3 |
| Cell text is formatted and placed | `a_table_takes_its_style_and_a_cell_its_own_properties`, `cell_text_takes_the_masters_other_style_under_the_tables_font_and_colour`, and the `table.rs` unit test of text. The probe decks of D6 |
| An edited deck draws as edited | `a_table_is_drawn_in_its_grid_with_its_merged_cells` moves the table and checks where it is drawn. Moving is the only edit a table takes, because its text is read-only (00001) |
| The fixtures are looked at again, and what differs is listed | `python3 scripts/render_compare.py --out <directory>` on 2026-12-09. The spec's "What still differs in tables" |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-10 |

The render tests were seen failing against the engine before this build. `cell_text_takes_the_masters_other_style_under_the_tables_font_and_colour` was seen failing, at 18 px, before the master's other style was read. `the_styles_line_covers_the_line_the_cell_after_states` was seen failing before the edge order changed, and the outline check before tables outlined themselves. The merged-cell render test and its three `table.rs` unit tests were seen failing against the rules before merged cells followed PowerPoint. The two edge tests that leave the cell after's own line undrawn were seen failing before step 3 changed. These checks were seen failing when their rule was taken out of the engine:

- a cell's own line before the style's;
- bands counted after the first row and column;
- the parts' order, by reordering the `Part` enum.
