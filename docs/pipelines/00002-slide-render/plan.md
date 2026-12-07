# Slide render: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **A group's child space in the inspection** (D3). Done.
2. **`render` in the engine, the replica and the command line** (D1, D2). Done.
3. **The comparison script** (D4). Done.
4. **What the wireframe leaves out.** Every fixture looked at, and what is left out listed in the spec. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The comparison needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| The command line draws a deck, one SVG a slide, in show order | `crates/deckify-cli/tests/cli.rs`: `render_draws_each_slide_to_its_own_file`. `crates/deckify-engine/tests/render.rs`: `each_shown_slide_is_a_page_of_the_slide_size` |
| A browser displays each file | Every slide of every fixture parses as XML: `tests/fixtures.rs`, `every_deck_draws_each_slide_as_svg`. Chrome drew slides of ten decks from the comparison on 2026-12-07, looked at by eye and not by a test |
| Shapes are outlined at their frames, with their text | `tests/render.rs`: `a_shape_is_outlined_at_its_frame_with_its_text` |
| A shape in a group is drawn where the group places it | `tests/render.rs`: `a_shape_in_a_group_is_drawn_where_the_group_places_it` |
| Tables, pictures and other content | `tests/render.rs`: `a_picture_a_browser_shows_is_embedded_and_anything_else_is_named`, `a_table_shows_its_cells_and_a_graphic_says_what_it_holds` |
| An edited deck draws as edited | `tests/render.rs`: `an_edit_is_drawn_where_it_put_the_shape_and_the_text` |
| A script shows the drawing beside a rendering of the same deck | `python3 scripts/render_compare.py --out <directory>`, run by hand on 2026-12-07 over every fixture: 24 decks compared and `empty.pptx` skipped. The first run had no failure; the second timed out once, on a deck that then passed alone (D4) |
| What the wireframe leaves out is written down | The spec's "What the wireframe leaves out, most visible first" |
| The checks run in one command | `moon check --all` |
