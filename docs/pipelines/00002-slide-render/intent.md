---
status: in-progress
---

# Slide render

## Problem

deckify opens, edits and writes decks, but it draws nothing. Nobody can see a slide as the engine reads it, or how much of the slide that reading leaves out.

- An agent that edits a deck can only check the result through numbers in the inspection, or by opening the file in PowerPoint.
- The engine reads where each shape is and what text it holds. It reads nothing about how a shape looks: no fill, outline, geometry, rotation, font, size or colour, and nothing from the theme. Nobody knows how much of a real deck that leaves out.
- Mempipe's original tab for a deck, which pipeline 00001 names as the first pipeline that draws, will need slides drawn. It needs to know what the engine is missing first.

On 2026-12-07 the operator chose the first step of drawing: a wireframe of each slide from what the engine already reads, made from the command line, with text laid out by the browser. The operator asked for it so the engine's drawing can be looked at beside a rendering of the same deck, and what it leaves out found. That request is the approval of this intent.

## Proposed outcome

The outcome is true when:

- **The command line draws a deck.** It writes one SVG file for each slide in the order the deck shows them. A browser displays each file.
- **Each slide is drawn as a wireframe of what the engine reads.**
  - Every shape that has a frame is outlined at that frame, on a page of the slide's size.
  - A shape in a group is drawn where the group places it on the slide.
  - Each text body is shown inside its shape, as paragraphs, and the browser wraps it to the shape's width.
  - A table shows the text of its cells.
  - A picture in a format a browser displays is shown at its frame.
  - Anything else is a labelled outline that says what it is.
- **An edited deck draws as edited,** so a moved shape or typed text shows where the edit put it.
- **A script shows the drawing beside a rendering of the same deck.** For a deck, it makes the engine's SVG and an image of each slide rendered from the file, and writes one page that shows them side by side.
- **What the wireframe leaves out is written down.** The fixtures are looked at that way, and what the wireframe misses is listed, most visible first.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- Agents that edit decks, which can look at what they changed.
- The operator, who decides what to draw next from that list.
- The later pipeline for Mempipe's original tab.

## Constraints

- **A wireframe only.** No fill, outline style, geometry, rotation, font, text size or colour, theme, or shape inherited from the layout or the master. Those are the next step, chosen from that list.
- **The browser lays out the text.** The engine does not measure fonts or break lines.
- **Drawing does not change editing.** No command, shared fact, or reading rule changes.
- **Where the file format leaves how a slide looks open, a rendered deck is the evidence.**
- **Do not copy implementation code from third-party renderers.** Dependencies must be compatible with this repository's source-available license.

## Open questions

None.
