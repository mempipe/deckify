---
status: in-progress
---

# Text formatting

## Problem

Pipeline 00002 draws each slide as a wireframe and lists what it leaves out. Every text is drawn at 18 px in one font, black, left-aligned and without bullets. The list shows that text formatting is what it leaves out most often:

- Text size, font, bold, italic and colour are stated on 55 of the fixtures' 111 slides, in 16 of 25 decks.
- Alignment, bullets and spacing are stated on 55 slides, in 14 decks.
- Every title and body placeholder also takes its size, font, colour and bullets from its layout, its master and the theme, which the counts leave out.

So small text overflows its shape, titles look like body text, and centred text is drawn on the left.

On 2026-12-07 the operator chose text formatting as the next step, for runs and paragraphs, built on the same branch as 00002. That request is the approval of this intent.

## Proposed outcome

The outcome is true when:

- **Drawn text takes its run's formatting:** size, typeface, bold, italic, underline, strikethrough, capitals, superscript and subscript, and colour.
- **Drawn paragraphs take their formatting:** alignment, indents, bullets and numbering, space before and after, and line spacing.
- **What a run or paragraph does not state is taken from where the file gives it:** the shape's own list style, the layout's and the master's placeholder, the master's text styles or the presentation's default style, the shape's theme style reference, and the theme's fonts and colours. Each rule the drawing uses is checked against a rendered deck.
- **Typed text and edited decks draw with the formatting the edit gave them.**
- **The fixtures are looked at again,** and what still differs in text is listed.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- The operator and agents, who look at the engine's drawing.
- The later pipeline for Mempipe's original tab.

## Constraints

- **Runs and paragraphs only.** A text body's anchoring, insets, autofit, columns and rotation wait. So do the text in table cells, and shape fills, outlines and geometry.
- **The browser lays out the text,** as in 00002.
- **Drawing does not change editing.** No command, shared fact, or reading rule changes.
- **Where the file format leaves how text looks open, a rendered deck is the evidence.**
- **Do not copy implementation code from third-party renderers.** Dependencies must be compatible with this repository's source-available license.

## Open questions

None.
