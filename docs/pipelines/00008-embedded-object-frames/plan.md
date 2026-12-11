# Embedded object frames: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Probe what PowerPoint reads,** and record it in D1. Done.
2. **Read each embedded object's fallback frames, `spid` attributes and legacy shape** in `import.rs`, from the legacy drawing parts the slide relates to. Done.
3. **Export them** when the object's frame, or a group frame holding it, changes (D1). Done.
4. **Check the deck in PowerPoint** with `scripts/powerpoint_check.py`. Done.
5. **Lock an object whose legacy shape cannot be removed, and the groups holding it** (D2). Record where PowerPoint and the standard differ. Done.
6. **Keep each `spid`,** as the operator ruled (D1). Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The PowerPoint check needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| No accepted edit leaves PowerPoint showing the object otherwise than the engine | `python3 scripts/powerpoint_check.py fixtures/real-world/zenodo-5007775-ole-figures.pptx` on 2026-12-11: 6 copies checked, none failed. Before the change, the `frames`, `slides-then-edits` and `all` copies failed. `tests/export.rs`: `a_moved_or_resized_embedded_object_leaves_no_legacy_shape_behind` and `a_moved_group_holding_an_embedded_object_leaves_no_legacy_shape_behind`. PowerPoint's PDF of a copy the engine moved draws the object once |
| An edit that does not reach the object leaves its legacy shape | `an_edit_that_does_not_move_an_embedded_object_leaves_its_legacy_shape` |
| The inspection says which frame commands an embedded object refuses | `an_embedded_object_whose_legacy_shape_cannot_be_removed_cannot_be_moved`: a legacy drawing part that is not well-formed or not UTF-8, an object with no fallback picture, and one whose only picture is in a Choice, each for the object and for a group holding it. `deckify apply` refuses to move the reviewers' legacy-only decks. Otherwise it refuses none |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-11 |

The tests of a moved object and a moved group, and the lock test, were seen failing before the code they check. The group test was seen failing again when a group's change was not passed to the shapes it holds, and the lock test when a group did not take its object's lock. The two tests of a moved object and a moved group were seen failing while the export still removed the `spid`.
