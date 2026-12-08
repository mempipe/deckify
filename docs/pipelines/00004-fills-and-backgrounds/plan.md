# Fills and backgrounds: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Read fills, outlines, style references, backgrounds and the theme's lists when the deck opens** (D1). `fill.rs` holds the types and parsers, and the importer fills them. Done.
2. **Resolve and draw each shape's fill and outline** (D2, D4), with tests on patched copies of `basic.pptx`. Done.
3. **Draw each slide's background and the layout's and master's shapes behind it** (D3). Done.
4. **Check each rule against rendered probe decks,** and fix what differs. Done.
5. **Look at every fixture again,** and list what still differs. Done.
6. **Fill a shape with the slide's background where it asks** (D6), found on a fixture slide after step 5. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The comparison needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| Each shape is drawn with its fill and outline, stated or from its theme style reference | `crates/deckify-engine/src/fill.rs` unit tests. `crates/deckify-engine/tests/render.rs`: `a_shape_takes_its_fill_and_outline_from_itself_or_its_theme_style`, `a_gradient_blends_in_linear_light`, `a_shape_can_take_the_slides_background`. `crates/deckify-engine/src/style.rs`: `hue_saturation_and_luminance_change_the_colour_in_hsl`. The probe decks of D2 and D4, by eye and by sampled pixels |
| Each slide is drawn on its background | `tests/render.rs`: `a_slide_is_drawn_on_its_background_behind_its_layout_and_master_shapes`. The probe decks of D3 |
| The layout's and master's shapes are drawn behind the slide's, unless hidden | The same test, and the probe decks of D3 |
| Light text on a fill or panel can be read | The seven slides 00003 listed, looked at on 2026-12-08 beside their PDFs |
| An edited deck draws as edited | `tests/render.rs`: `a_placeholder_takes_its_layouts_fill_and_so_does_a_new_slides`, which moves a filled placeholder and adds a slide |
| The fixtures are looked at again, and what differs is listed | `python3 scripts/render_compare.py --out <directory>` on 2026-12-08: 24 decks compared, none failed. The spec's "What still differs" |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-08 |

The four new tests in `tests/render.rs` failed against the engine before this build, which drew no fill, outline or background. Each test's individual rules, such as an outline of no width, were not seen failing on their own, apart from two added later:

- `a_shape_can_take_the_slides_background` (D6) failed before its fix. Its rule that a fill the shape states wins was also seen failing on its own, against the earlier rule that put the background first.
- The hue and saturation test failed with only `lumMod` and `lumOff` applied, as before this build.
