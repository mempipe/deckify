---
status: in-progress
---

# Fills and backgrounds

## Problem

Pipelines 00002 and 00003 draw each slide as a wireframe with formatted text. Every shape is a thin dashed outline on a white page. The 00002 list of what the wireframe leaves out puts shape fills and outlines next, after text formatting, which 00003 drew:

- Shapes state their own fill on 34 of the fixtures' 111 slides, in 12 of 25 decks. They state an outline on 41 slides, in 14 decks.
- Shapes on 18 slides, in 9 decks, take their fill or outline from the theme through a style reference.
- 8 slides, in 3 decks, state their own background. Every one of the 36 masters states one: 16 masters, in 5 decks, give a colour, one gives a picture, and 19 take it from the theme.
- Layouts in 6 decks and masters in 4 decks hold shapes of their own, such as panels, bars and logos, which show behind the slide. None is drawn.

So coloured boxes, banners and panels are blank outlines. Since 00003, text that the file colours white now draws white. On 7 slides in 5 decks, that text is invisible, because the fill or panel behind it is not drawn.

On 2026-12-08 the operator approved this intent, and ruled that shape geometry waits for its own pipeline.

## Proposed outcome

The outcome is true when:

- **Each shape is drawn with its fill and its outline,** stated on the shape or taken from the theme through its style reference. A shape with no fill shows what is behind it.
- **Each slide is drawn on its background,** from the slide, its layout or its master, and through the theme where the background refers to it.
- **The layout's and the master's own shapes are drawn behind the slide's,** unless the slide or its layout hides them.
- **Light text on a fill or panel can be read** wherever the fill or panel is one the drawing draws.
- **An edited deck draws as edited,** as in 00002.
- **The fixtures are looked at again,** and what still differs in fills, outlines and backgrounds is listed, most visible first.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- The operator and agents, who look at the engine's drawing.
- The later pipeline for Mempipe's original tab.

## Constraints

- **Fills, outlines and backgrounds only.** Effects such as shadow, glow and 3-D wait. So do table styles, rotation and flips, a text body's anchoring, insets and autofit, and charts, SmartArt and embedded objects.
- **Shape geometry waits for its own pipeline,** including lines and connectors.
- **Drawing does not change editing.** No command, shared fact, or reading rule changes.
- **Where the file format leaves how a shape looks open, a rendered deck is the evidence.**
- **Do not copy implementation code from third-party renderers.** Dependencies must be compatible with this repository's source-available license.

## Open questions

None.
