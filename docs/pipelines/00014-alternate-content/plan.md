# Alternate content: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Select a branch of an `mc:AlternateContent`** in `import.rs` (D1), and read the selected shapes into the source shape. Done.
2. **Draw the selected shapes** in `render.rs` where the `mc:AlternateContent` stands, building them with `read.rs`'s `shapes()` as they are drawn (D2). Done.
3. **Keep the selected shapes out of the way** of clicks and of a layout's placeholders (D4). Done.
4. **Draw an embedded object as its picture** (D3). Done. The fixture's picture is EMF, so it is named, not shown.
5. **Check the three real-world decks against PowerPoint** with `scripts/render_compare.py`, as a benchmark. Done.
6. **Move an embedded object's legacy shape with it** in `export.rs`, sharing the drawing's group placement through `space.rs` (D5). Done.
7. **Check the recorded rules against the standard,** keep those PowerPoint breaks too (D6), and fix the rest (D7). `compat.rs` holds the rules of Part 3. Done.
8. **Read alternate content around a layout's placeholder and within a paragraph** (D2). Done.
9. **Give every reader its elements through `compat.rs`,** and lock what stands inside alternate content (D8). Lock an embedded object whose legacy shape cannot follow it (D5). Done.
10. **Refuse a saved session whose seed differs** from the one the engine writes (D9). Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The tests named below are in `crates/deckify-engine/tests/`.

| Outcome | Verified by |
| --- | --- |
| A Choice is selected when the engine understands every namespace it requires, otherwise the Fallback, otherwise nothing | `render.rs`: `alternate_content_draws_the_first_choice_the_engine_understands_or_else_its_fallback`, over seven branch sets on `basic.pptx` |
| The selected content is drawn in its group's space, without a dashed frame | `render.rs`: `selected_content_is_drawn_in_its_groups_space_without_a_frame` |
| A click on the selected content reaches the shape under it (D4) | `render.rs`: `what_alternate_content_draws_lets_clicks_through_to_the_shapes_under_it` checks the drawing tells the browser so. The editor was not driven |
| A layout's placeholder in the selected branch is not drawn (D4) | `render.rs`: `a_layouts_placeholder_inside_alternate_content_shows_only_through_the_slides` |
| A selected placeholder takes its layout's frame | `render.rs`: `a_selected_placeholder_without_a_frame_takes_its_layouts` |
| Each of the 77 ink strokes and both equations is drawn | `render.rs`: `the_fixtures_ink_and_equations_are_drawn_from_their_fallbacks`. `scripts/render_compare.py` on 2026-12-20: ink slides 3, 4 and 6 and math slides 4 and 21 line up with PowerPoint |
| The embedded object is drawn as its picture | Not met for the fixture, whose picture is EMF. The operator deferred drawing EMF (D3). `render.rs`: `an_embedded_object_is_drawn_as_its_picture` checks the EMF is named, and that a picture a browser shows fills the frame |
| An export keeps every `mc:AlternateContent` as it was | `export.rs`: `alternate_content_is_exported_as_it_was_on_an_edited_slide`, for one on a slide and one in a moved group. `fixtures.rs`: `every_deck_opens_validates_and_exports_unchanged` for an unedited deck. Moving an embedded object changes only its fallback picture's frame there, by [00008 D1](../00008-embedded-object-frames/spec.md#d1--a-moved-embedded-object-leaves-no-legacy-shape-behind) |
| A moved embedded object states one place everywhere (D5) | `export.rs`: `a_moved_or_resized_embedded_object_states_its_place_everywhere`, `a_moved_group_puts_the_legacy_shape_where_its_embedded_object_shows` and `an_embedded_object_without_a_fallback_picture_moves_with_its_legacy_shape`. `an_embedded_object_whose_legacy_shape_cannot_be_moved_cannot_be_moved` covers the locks. `scripts/powerpoint_check.py` on the `ole-figures` deck on 2026-12-26: 6 copies, none failed. D5 lists the other PowerPoint checks |
| The inspection and commands are unchanged, except for which embedded objects are locked (D5) | `render.rs`: the first test checks the inspection and the next shape's ID. `deckify inspect` and `deckify schema` built before and after the change, on all 26 fixtures on 2026-12-20: the output is byte for byte the same. Run again on 2026-12-25 after the review fixes, and on 2026-12-26 after D5, each against the build before: still the same |
| Nothing else is drawn differently | `deckify render` against `main`, on all 26 fixtures: the 6 slides above differ, and slide 2 of `basic.pptx`, which only gains an empty wrapper because its selected shape has no frame. On 2026-12-25, against the build before the review fixes: the five ink and equation slides differ only in the selected shapes' IDs and that wrapper, and so does `basic.pptx` slide 2. On 2026-12-26, D5 changed no drawing |
| A placeholder takes from one inside alternate content, and text inside it is drawn (D2) | `render.rs`: `a_placeholder_takes_from_a_layouts_and_masters_inside_alternate_content` and `text_inside_alternate_content_is_drawn_as_one_character`, both seen failing before the fix. PowerPoint showed the same in probes on 2026-12-26. No fixture draws or inspects differently |
| Each fix in D7 | `render.rs`: `a_linear_gradients_angle_scales_with_the_shape_only_where_it_says_so`, `a_path_gradient_follows_a_rectangle_or_its_shape`, `colours_follow_the_standards_own_examples`, `a_frame_may_state_its_units`, `a_hidden_shape_is_not_drawn` and `an_ignorable_wrapper_shows_its_content_only_where_it_says_to_process_it`. `open.rs`: `a_deck_that_requires_a_namespace_the_engine_does_not_understand_is_refused`. `commands.rs`: `each_refusal_says_why`. `export.rs`: `an_edit_leaves_no_stale_count_in_the_documents_properties`, and `a_rebuilt_slide_list_keeps_what_its_own_tag_declares`. `geometry.rs`: `a_pin_checks_its_lower_bound_first`. The probe gradients and colours were drawn beside PowerPoint's on 2026-12-26 and agree, apart from the PDF's own colours (00004 D4) |
| D7 changes no fixture | `deckify inspect` and `deckify render` on all 26 fixtures on 2026-12-26, against the build before: the same. `scripts/powerpoint_check.py` on two decks whose document properties are rewritten: 12 copies, none failed |
| An element inside alternate content reads as it does outside it (D8) | `render.rs`: `an_element_inside_alternate_content_draws_as_it_does_outside_it`, over 30 elements of one slide, `alternate_content_around_a_groups_properties_counts_as_one_shape` and `an_element_the_file_says_to_ignore_is_not_read` |
| What stands inside it is not edited (D8) | `export.rs`: `text_and_frames_inside_alternate_content_are_not_edited` and `a_slide_list_that_holds_more_than_its_entries_is_read_but_not_changed` |
| A saved session is refused when the engine reads the deck's text differently (D9) | `sync.rs` in `deckify-engine-yrs`: `joining_refuses_a_state_seeded_with_other_text`, seen failing before the check |
| D8 changes no fixture | `deckify inspect` and `deckify render` on all 26 fixtures on 2026-12-26, against the build before: the same. The saved files were not opened in PowerPoint again |
| The checks run in one command | `moon check --all`: 25 tasks passed on 2026-12-20, on 2026-12-25 after the review fixes, and on 2026-12-26 after D5, after D7, after step 8 and after step 9 |

The five render tests were seen failing against the engine before the change. So were the click and layout placeholder tests, against the first build of this pipeline, and the four embedded object tests, against the export before D5. The tests for D7 and D8, and those for the locks added to D5, were seen failing against the engine before them. The export test passes before the change too: export already copied the markup. It guards the outcome rather than a fix.

**Seen, not fixed:** on math slide 21, a bullet is drawn at the left of the equation's placeholder. The fallback's only run is a space with `a:noFill`, and the engine does not model a run's `a:noFill`, so the bullet takes the default colour.
