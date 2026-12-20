---
status: draft
---

# Alternate content

## Problem

A deck can hold markup that only some applications understand. It wraps that markup in `mc:AlternateContent`. Each `mc:Choice` holds markup that needs a namespace its `Requires` attribute names. The `mc:Fallback` holds markup that any reader can use. [ECMA-376](https://ecma-international.org/publications-and-standards/standards/ecma-376/) Part 3, Markup Compatibility and Extensibility, defines how a reader selects among them. A reader that understands none of the choices processes the fallback.

The engine reports every `mc:AlternateContent` in a shape tree as opaque markup ([00001](../00001-deck-engine/spec.md)). The drawing draws nothing for opaque markup ([00002 D2](../00002-slide-render/spec.md#d2--what-the-wireframe-draws)). So content that the file says any reader can show is left blank.

In the fixtures, at `9c3ad6f`:

- **Ink.** `zenodo-19727840-ink.pptx` holds 77 ink strokes inside groups. Each choice requires `p14`, and each fallback holds a picture of the stroke.
- **Equations.** `zenodo-15563088-lesson-with-math.pptx` holds 2 equations in a slide's shape tree. Each choice requires `a14`. Each fallback holds a shape filled with a picture of the equation.
- **An embedded object.** `zenodo-5007775-ole-figures.pptx` holds one in a graphic frame. The choice requires `v`. The fallback holds the object with its picture, and the engine draws an outline labelled `ole`.
- **Transitions.** `zenodo-4443968-many-layouts.pptx` holds 15 in its layouts and master. The fallbacks hold transitions, which have nothing to draw.

[Issue 29](https://github.com/mempipe/deckify/issues/29) lists these with the other drawing gaps found on the real-world decks.

## Proposed outcome

The outcome is true when:

- **The drawing shows the content ECMA-376 Part 3 selects** for every `mc:AlternateContent` in a shape tree, a group or a graphic frame, on a slide, its layout or its master. For every case in the fixtures that is the fallback, because the engine understands none of the choices. In particular:
  - each of the 77 ink strokes is drawn;
  - both equations are drawn;
  - the embedded object is drawn as its picture, not as a labelled outline.
- **An exported deck keeps every `mc:AlternateContent` as it was,** choices and fallback, whether or not other parts of the slide were edited.
- **Commands are unchanged.** They treat alternate content as they do today.
- **`moon check --all` passes,** with tests covering how a choice or the fallback is selected.

## Affected users and systems

- People who view a deck in the editor, and agents that read the drawing.
- The engine's drawing, `deckify render`, and the editor that shows it.

## Constraints

- **ECMA-376 is the primary specification** ([00011 D8](../00011-browser-editor/spec.md#d8--ecma-376-is-the-primary-specification)). The selection rule comes from Part 3. The spec cites its part, edition and clause.
- **No Office extension is drawn natively.** The engine does not draw `a14` equations, `p14` ink or VML. It draws what the selection gives.
- **The engine's commands do not change.** Editing what a fallback holds is not part of this work.
- **Binding decisions from earlier pipelines apply.**

## Open questions

- Should the inspection report what the selected content holds, such as a picture? It would let an agent tell an equation or an ink stroke from other markup. Or should it keep reporting only the element name, as it does now?
