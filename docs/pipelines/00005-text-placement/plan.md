# Text placement: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Read each body's anchor, insets, wrapping and shrinking when the deck opens** (D1). `Placement` in `style.rs` holds them, and the importer fills it. Done.
2. **Take each attribute from the slide, its layout and its master, and draw the text at its anchor, inset, unwrapped and shrunk** (D1 to D5), with a test on a patched copy of `basic.pptx`. Done.
3. **Check each rule against a rendered probe deck,** and fix what differs. Done.
4. **Look at every fixture again,** and list what still differs. Done.
5. **Draw no space above a body's first paragraph or below its last, unless the body asks** (D8), found in review and checked with a second probe deck. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The comparison needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| Text sits where its body anchors it, taken from the layout and master | `crates/deckify-engine/tests/render.rs`: `text_sits_where_its_body_places_it`, whose title takes the master's anchor through a layout that states none. The probe deck of D1 and D2 |
| Text is inset as its body states, or by the default | The same test, whose subtitle takes the master's left inset. The probe deck of D3 |
| Text that asks not to wrap does not wrap | The same test. The probe deck of D4 |
| Text that asks to shrink is drawn at the size and spacing it states | The same test. The probe deck of D5, measured by the pitch between baselines |
| No space is drawn above a body's first paragraph or below its last, unless the body asks | The same test, whose subtitle's two paragraphs both state space before and after. `a_body_can_ask_for_its_first_and_last_paragraph_spacing`. Both probe decks, measured before and after (D8), and two fixture slides |
| An edited deck draws as edited | The same test types into the shrunk subtitle and adds a slide, whose title takes the master's anchor |
| The fixtures are looked at again, and what differs is listed | `python3 scripts/render_compare.py --out <directory>` on 2026-12-09: 24 decks compared, none failed. The spec's "What still differs" |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-09 |

`text_sits_where_its_body_places_it` failed against the engine before this build, which drew every body at the top with the default insets. Its edit checks were added after the build and were not seen failing. Its checks of D8 failed before D8's changes, and so did `a_body_can_ask_for_its_first_and_last_paragraph_spacing`. Its check of a right-aligned line that does not wrap was not seen failing.
