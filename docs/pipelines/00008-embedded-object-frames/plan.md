# Embedded object frames: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Probe what PowerPoint reads,** and record it in D1. Done.
2. **Read each embedded object's fallback frames, `spid` attributes and legacy shape** in `import.rs`, from the legacy drawing parts the slide relates to. Done.
3. **Export them** when the object's frame, or a group frame holding it, changes (D1). Done.
4. **Check the deck in PowerPoint** with `scripts/powerpoint_check.py`. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The PowerPoint check needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| No accepted edit leaves PowerPoint showing the object otherwise than the engine | `python3 scripts/powerpoint_check.py fixtures/real-world/zenodo-5007775-ole-figures.pptx` on 2026-12-11: 6 copies checked, none failed. Before the change, the `frames`, `slides-then-edits` and `all` copies failed. `tests/export.rs`: `a_moved_or_resized_embedded_object_leaves_no_legacy_shape_behind` and `a_moved_group_holding_an_embedded_object_leaves_no_legacy_shape_behind`. PowerPoint's PDF of a copy the engine moved draws the object once |
| An edit that does not reach the object leaves its legacy shape | `an_edit_that_does_not_move_an_embedded_object_leaves_its_legacy_shape` |
| The inspection says which frame commands an embedded object refuses | `an_embedded_object_whose_legacy_drawing_cannot_be_read_cannot_be_moved`. Otherwise it refuses none |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-11 |

The three tests of a moved object, a moved group and an unreadable legacy drawing were seen failing before the change. The group test was seen failing again when a group's change was not passed to the shapes it holds.
