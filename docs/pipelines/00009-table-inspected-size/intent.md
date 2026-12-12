---
status: in-progress
---

# Table inspected size

## Problem

`deckify inspect` gives a table the width and height its frame states. PowerPoint does not size a table from its frame. It sizes it from its columns, and from its rows grown to fit their text. When a file states a frame its grid does not have, the inspection reports a size the slide does not show. Issue #5 tracks it.

An agent that plans a layout around a table's reported size is the one this misleads.

The fixtures hold 33 tables. On 2026-12-11 PowerPoint opened each fixture deck, and each table's frame was read back through AppleScript:

- **29 tables in 9 decks:** PowerPoint shows the size the frame states. PowerPoint wrote these decks, and it writes the size it lays out.
- **4 tables in `zenodo-5118798-google-slides.pptx`:** each states a frame of 3,000,000 by 3,000,000 EMU. PowerPoint shows the grid's width, and a taller height. For `slide:257/shape:2` it shows 7,239,000 by 4,358,310 EMU. Its columns sum to 7,239,000 and its rows' stated heights to 4,191,000.

Google Slides wrote that deck. The 4 widths are wrong by up to 5,809,475 EMU, and the 4 heights by up to 1,358,310 EMU.

The engine's drawing already sizes a table this way, since pipeline 00007. Only the inspection reports the stated frame.

On 2026-12-06 the operator decided that `scripts/powerpoint_check.py` compares a table's offset only, and that this issue tracks the reading.

## Proposed outcome

The outcome is true when:

- **The inspection reports a table's width as PowerPoint shows it,** on every fixture table.
- **The inspection reports a table's height as the open question decides.**
- **`scripts/powerpoint_check.py` compares each size the inspection reports for a table,** and finds no difference on the fixtures.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- Agents and the operator, who read the inspection to plan an edit.

## Constraints

- **The inspection only.** What the engine draws, and what an export writes, do not change.
- **No text measuring.** Measuring text in its fonts is #13.

## Open questions

- PowerPoint shows a table's height after its rows grow to fit their text, and the engine does not measure text (#13). For the 29 tables PowerPoint wrote, the stated height is the height PowerPoint shows. For the 4 Google Slides tables, the stated height is 3,000,000 EMU, and the rows' stated heights sum to as much as 4% less than PowerPoint shows. Should the inspection report the stated height, the larger of the stated height and the rows' sum, or no height for a table?
