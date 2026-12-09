---
status: draft
---

# Shape geometry

## Problem

Pipeline 00004 draws each shape's fill and outline, but every shape is still a rectangle at its frame. The file says otherwise for many shapes:

- **Geometry.** Besides rectangles, lines and connectors, the fixtures' slides use 10 of the format's preset shapes, and 2 slides draw a custom outline. Together they are on 19 slides in 11 decks. Rounded rectangles are on 9 slides, right arrows on 6 and ellipses on 5. Seven others, such as a triangle, a cloud callout and a brace, are on one slide each. Each is drawn as a rectangle, which covers more of the slide than the shape does.
- **Lines and connectors.** They are on 15 slides in 10 decks, and none is drawn, so diagrams lose the lines that join their boxes. Arrowheads are stated on 11 slides in 8 decks.
- **Rotation and flips.** Shapes are rotated on 9 slides in 7 decks, and flipped on 11 slides in 8 decks. They are drawn upright and unmirrored. On 3 slides a rotated shape holds text, which is drawn level.

The 00004 spec lists shapes drawn as rectangles and missing lines among the most visible differences left in the drawing. Issue #9 tracks them.

## Proposed outcome

The outcome is true when:

- **Each shape is drawn in its geometry,** preset or custom, with the adjustments it states, filled and outlined as 00004 draws a rectangle.
- **Lines and connectors are drawn,** with the arrowheads they state.
- **A rotated or flipped shape is drawn turned or mirrored,** and its text turns with it.
- **Text sits in the text box its shape's geometry gives,** inset as 00005 insets it.
- **An edited deck draws as edited,** as in 00002.
- **The fixtures are looked at again,** and what still differs in shapes is listed, most visible first.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- The operator and agents, who look at the engine's drawing.
- The later pipeline for Mempipe's original tab.

## Constraints

- **The shape's outline, its lines and its turn only.** Effects such as shadows, glow and 3-D wait. So do tables (#10) and vertical text.
- **Drawing does not change editing.** No command, shared fact, or reading rule changes.
- **Where the file format leaves how a shape is drawn open, a rendered deck is the evidence.**
- **Do not copy implementation code from third-party renderers.** Dependencies must be compatible with this repository's source-available license.

## Open questions

- The format defines 187 preset shapes, and the fixtures use 13 of them besides the rectangle. Should every preset be drawn, or only those the fixtures use, with the rest still drawn as rectangles?
