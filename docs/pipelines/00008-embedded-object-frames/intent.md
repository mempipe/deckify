---
status: in-progress
---

# Embedded object frames

## Problem

`move_shape` and `resize_shape` accept an embedded object, and the engine moves or resizes it. When PowerPoint opens the edited deck, it shows the object where the engine put it, and a second picture of it at its old place and size. The engine and the written file show one shape. The export validates, so nothing warns the user. Issue #4 tracks it.

The file places an embedded object in three places, and the engine rewrites only the first:

- the graphic frame's `p:xfrm`;
- a shape in the slide's legacy drawing part, such as `ppt/drawings/vmlDrawing1.vml`, which the object names by `spid`;
- the fallback picture inside `mc:Fallback`, with its own `a:xfrm`.

Which of the other two PowerPoint draws the extra picture from is not known.

The fixtures hold one embedded object: `slide:257/shape:2` in `fixtures/real-world/zenodo-5007775-ole-figures.pptx`. `scripts/powerpoint_check.py` reports it as "PowerPoint shows 3 shapes, the engine 2" for the deck's `frames`, `slides-then-edits` and `all` copies.

Math and ink shapes also carry fallback copies: 2 math shapes and 77 ink shapes, in two fixture decks. They are opaque, so no command edits them.

The operator decided on 2026-12-06 to file this and fix it later.

## Proposed outcome

The outcome is true when:

- **No edit the engine accepts leaves PowerPoint showing an embedded object other than as the engine shows it.** `scripts/powerpoint_check.py` on `zenodo-5007775-ole-figures.pptx` reports no difference for any copy.
- **The inspection says which frame commands an embedded object refuses, if any,** as it says for a table's size.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- Agents and the operator, who edit decks with the engine.
- Anyone who opens an edited deck in PowerPoint.

## Constraints

- **Embedded objects only.** Other shapes with fallback copies stay as they are.
- **A change to which commands an embedded object takes changes 00001 D6,** which the operator approved. The new decision names it with an `Overturns:` line.

## Open questions

- Should `move_shape` and `resize_shape` refuse an embedded object, or rewrite all three places the file states it? Refusing is the small change: the inspection marks the frame `move_locked` and `resize_locked`, as a table is marked `resize_locked`. Rewriting needs a probe to learn which place PowerPoint draws the extra picture from. It then rewrites the fallback picture's frame, and the legacy drawing shape's position, which VML states in points in a CSS `style` attribute.
