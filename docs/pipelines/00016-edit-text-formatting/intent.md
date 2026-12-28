---
status: in-progress
---

# Edit text formatting

## Problem

A person editing a deck can type, but cannot make a word bold. The editor's toolbar adds and deletes slides, undoes, redoes and downloads. The engine has nine commands, and none of them changes how text looks. Typed text takes the formatting of the character before it, and that is the only formatting an edit gives.

The engine already reads and draws this formatting ([00003](../00003-text-formatting/spec.md)). An agent cannot use what it reads: the inspection lists a paragraph's text and not its formatting. So an agent cannot find the bold words in a deck, or change them.

Decks use this formatting often. This was counted on 2026-12-28 in the 112 slides of the sample decks, from what each run of text states for itself:

| Formatting | Slides that state it | Decks that state it |
| --- | --- | --- |
| Size | 55 | 16 |
| Bold | 38 | 15 |
| Colour | 35 | 13 |
| Italic | 8 | 4 |
| Underline | 5 | 3 |

It leaves out formatting that text takes from its layout, its master or the theme, and text in charts and diagrams.

[Pipeline 00001](../00001-deck-engine/spec.md#deferred) deferred formatting commands. On 2026-12-28 the operator chose them as the next work, starting with bold, italic, underline, size and colour.

## Proposed outcome

The outcome is true when:

- **A person formats selected text on the slide.** They can turn bold, italic and underline on and off, set the size in points, and set the colour. The selection can cover part of a word or several paragraphs of one shape.
- **A person formats a whole shape's text.** With a shape selected and its text not being edited, the same controls apply to all of its text.
- **A person sets formatting before typing.** With only a caret, turning bold on makes the text typed next bold.
- **The toolbar shows what the selected text has,** including formatting it takes from its layout, its master or the theme. It also shows when the selected text differs.
- **The usual keys work:** Command or Control with B, I and U.
- **Colours come from the deck's theme or are chosen freely.** A theme colour is saved as a theme colour, so it still follows the theme.
- **Turning formatting off works on inherited formatting.** In a title that is bold because its layout says so, a word can be made plain.
- **An agent can do the same.** Commands set this formatting on a range of text, and the inspection says which formatting text has.
- **Only what was asked for changes.** Making a word bold keeps its other formatting, its links and any markup the engine does not know. Text nobody formatted keeps its formatting in the file.
- **People can format together,** and every one of them ends with the same deck.
  - If two people set different things on the same text, such as bold and italic, both hold.
  - If two people set the same thing differently at the same time, one of the two holds, the same for everyone.
  - Text typed inside a range while someone else formats that range takes the new formatting.
- **Undo takes back a person's own formatting,** as it does their other edits.
- **PowerPoint opens the exported deck without a repair prompt** and reads the same formatting from it.
- **Every check that passed before still passes,** through `moon check --all` and `moon run demo:browser`.

## Affected users and systems

- People who edit a deck in a browser, alone or together.
- Agents that edit through the command line or the engine.
- Host applications, first Mempipe's app. The shared state gains a new kind of fact, so a new engine may refuse sessions saved by version 0.2.0. A host would export those decks with the old version first.
- The engine, its replica, its WebAssembly bindings, the command line, the editor package and the demo.

## Constraints

- **Out of scope, to follow later:** fonts, strikethrough, superscript and subscript, highlight, alignment, bullets, indents and spacing.
- **Text in tables stays read-only,** as does any text the engine cannot edit today.
- **Formatting follows the rules for shared state** in [00001 D7](../00001-deck-engine/spec.md#d7--the-shared-state-and-how-it-is-read), which binds this pipeline. No replica writes a repair, and replicas holding the same facts read the same deck.
- **Follow docxify where it fits.** Its replica already has bold, italic and underline as ranges over text, with rules for people formatting together.
- **The browser still lays out the text.** The engine does not measure it.
- **Other binding decisions from earlier pipelines apply.**

## Open questions

None.
