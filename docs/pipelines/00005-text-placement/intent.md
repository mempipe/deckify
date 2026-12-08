---
status: in-progress
---

# Text placement

## Problem

Pipeline 00003 draws text with its formatting, and 00004 draws the fills and outlines around it. But every text body is still placed the same way: at the top of its shape, at a fixed inset, wrapped to the shape's width. The file says otherwise for much of the text:

- **Anchoring.** 27 of the fixtures' 36 masters centre their title in its shape. 71 of the 111 slides have a title there, in 8 decks, and each is drawn at the top. Layouts in 18 decks and slides in 11 decks also centre text, or put it at the bottom.
- **Insets.** Masters in 18 decks, layouts in 5 decks and slides in 8 decks state their own insets. The drawing uses the default for every shape.
- **Wrapping.** Text on 16 slides in 11 decks asks not to wrap. The browser wraps it to the shape.
- **Shrinking.** Text on 7 slides in 4 decks asks to be drawn smaller so it fits its shape. It is drawn at full size and overflows.

The 00003 spec lists text sitting at the top of its shape as the most visible difference left in text. Issue #8 tracks it.

On 2026-12-09 the operator approved this intent.

## Proposed outcome

The outcome is true when:

- **Text sits where its body anchors it,** at the top, middle or bottom of its shape, with anchoring taken from the layout and master as other text properties are.
- **Text is inset from its shape's edges as its body states,** or by the default where nothing states it.
- **Text that asks not to wrap does not wrap.**
- **Text that asks to shrink to fit is drawn at the smaller size and spacing it states.**
- **An edited deck draws as edited,** as in 00002.
- **The fixtures are looked at again,** and what still differs in where text sits is listed, most visible first.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- The operator and agents, who look at the engine's drawing.
- The later pipeline for Mempipe's original tab.

## Constraints

- **Where text sits in its shape only.** Vertical and rotated text, columns, and table cell text wait. So do shape geometry (#9) and tables (#10).
- **Drawing does not change editing.** No command, shared fact, or reading rule changes.
- **Where the file format leaves how text is placed open, a rendered deck is the evidence.**
- **Do not copy implementation code from third-party renderers.** Dependencies must be compatible with this repository's source-available license.

## Open questions

None.
