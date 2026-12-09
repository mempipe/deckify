# Shape geometry: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Copy the standard's preset definitions with their license, and evaluate a geometry at a size** (D1). `geometry.rs` reads presets and `a:custGeom`, evaluates guides, and draws paths in points. Done.
2. **Read each shape's geometry, turn and arrowheads into `Look`** (D1, D3, D4). Done.
3. **Draw the fill through the filled paths, stroke the stroked paths, and draw lines with their heads** (D2, D3). Done.
4. **Turn and mirror shapes and groups, and turn text with them** (D4). Done.
5. **Place text in the geometry's text box** (D5). Done.
6. **Check each rule against rendered probe decks,** and fix what differs. The checks found four differences, now fixed: upside-down text when flipped down, a callout's pointer unfilled, lines showing past arrow points, and heads too small on thin lines. Done.
7. **Look at every fixture again,** and list what still differs. Done.
8. **Fix what review found,** each checked by a test and the third probe deck: arcs found in their path's own space, geometry evaluated at the size it is drawn, text in flipped groups, an end of type `none`, no shading without a fill, and guides that come to no number. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The comparison needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| Each shape is drawn in its geometry, with its adjustments, filled and outlined | `geometry.rs` unit tests: all 187 presets draw finite paths and text boxes at three sizes, a stated adjust value changes the path, a custom path is stretched to the frame, an arc keeps its curve when stretched, and formulas follow the standard. `tests/render.rs`: `a_shape_is_filled_and_outlined_in_its_geometry`, `a_shaded_face_is_drawn_only_over_a_fill` and `a_shape_in_a_stretched_group_is_evaluated_at_the_size_it_is_drawn`. The probe decks of D2 |
| Lines and connectors are drawn with their arrowheads | `a_line_is_drawn_with_its_arrowheads`, `a_connector_draws_the_heads_it_states_and_none_it_turns_off`, and the `fill.rs` unit test `a_line_can_turn_off_a_head_it_would_take_from_its_style`. The probe decks of D3 |
| A turned or flipped shape is drawn turned or mirrored, its text turning with it | `a_turned_or_flipped_shape_turns_its_text_with_it` and `a_flipped_group_mirrors_its_shapes_but_not_their_text`. The probe decks of D4 |
| Text sits in its geometry's text box | `text_sits_in_its_geometrys_text_box` |
| An edited deck draws as edited | `an_edit_is_drawn_where_it_put_the_shape_and_the_text`: a moved box turns about its new middle, and a resized ellipse is drawn at its new size |
| The fixtures are looked at again, and what differs is listed | `python3 scripts/render_compare.py --out <directory>` on 2026-12-09: 24 decks compared, none failed. The spec's "What still differs in shapes" |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-09 |

The new render tests were written after the code they test, so most were not seen failing against the engine before this build. That engine drew no geometry, and the tests look for geometry's elements. These checks were seen failing when their rule was taken out of the engine:

- the callout's fill reach;
- the upside-down text;
- the arrowhead's 2-point minimum;
- a line's square end showing past a pointed head;
- an arc found in its path's own space;
- geometry evaluated at the size it is drawn;
- text in a flipped group;
- an end of type `none`;
- no shading without a fill.
