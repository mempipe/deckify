# Text formatting: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Read every formatting source when the deck opens** (D1). `style.rs` holds the types and parsers, and the importer fills them. Done.
2. **Keep each inline's basis,** so typed text draws with the run it extends (D1). Done.
3. **Resolve and draw the formatting** (D2, D3), with tests on patched copies of `basic.pptx`. Done.
4. **Check each rule against rendered probe decks,** and fix what differs (D2). Done.
5. **Look at every fixture again,** and list what still differs in text. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The comparison needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| Runs take their size, typeface, bold, italic, underline, strikethrough, capitals, super- and subscript, and colour | `crates/deckify-engine/src/style.rs` unit tests on run, paragraph and list XML. `crates/deckify-engine/tests/render.rs`: `a_placeholder_takes_what_its_text_does_not_state_from_the_master_and_the_theme`, `a_footer_raised_text_and_a_number_follow_their_own_rules`. The rendered probe deck, by eye |
| Paragraphs take their alignment, indents, bullets, numbering and spacing | `tests/render.rs`: the two tests above, and `numbers_count_on_while_scheme_and_start_stay_the_same` for the numbering rules a rendered probe list showed. The rendered probe deck, by eye |
| What text leaves unstated comes from where the file gives it | `tests/render.rs`: `a_placeholder_takes_…`, `text_outside_a_placeholder_takes_the_presentation_default`, `a_slide_or_its_layout_can_rename_the_theme_colours`. Each rule in D2's tables was seen in a rendered PDF on 2026-12-07 |
| Colours resolve through the theme and their modifiers | `style.rs`: `a_scheme_colour_goes_through_the_map_and_its_modifiers`, including the tint rendered for `python-pptx.pptx` |
| Typed text and edited decks draw with their formatting | `tests/render.rs`: `typed_text_takes_the_properties_of_the_text_it_follows`, `text_outside_a_placeholder_…` (text typed into a shape with no text body) |
| The fixtures are looked at again, and what differs is listed | `python3 scripts/render_compare.py --out <directory>` on 2026-12-07: 24 decks compared, none failed. The spec's "What still differs in text" |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-07 |

Each new test in `tests/render.rs` failed before the change it covers. `a_footer_raised_text_and_a_number_…` was run against the earlier rules and failed at its first assertion, the footer; its later assertions were not seen failing on their own.
