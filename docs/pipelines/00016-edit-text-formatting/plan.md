# Edit text formatting: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Ranges in the shared state** (D1, D2, D3, D6), and `format_text` as a command. Done.
2. **Export** writes what was set and nothing else (D4). Done.
3. **The inspection** says how text looks, and lists the theme's colours (D5). Done.
4. **The editor's `format` module:** how a selection looks, and the commands that format it. Done.
5. **The toolbar's controls and the keys** (D7, D8). Done.
6. **PowerPoint reads the same formatting.** `scripts/powerpoint_check.py` writes a formatted copy of each deck and compares. Done.

## What is verified, and by what

`demo:browser` is `apps/demo/scripts/check-browser.mjs`, run by `moon run demo:browser` in Chrome on macOS.

| Outcome | Verified by |
| --- | --- |
| Selected text is formatted, in part of a word or over several paragraphs | `demo:browser` for part of a paragraph, from the toolbar and the keys. `packages/editor/src/format.test.ts` for several paragraphs |
| A selected shape's whole text is formatted | `demo:browser`, and `format.test.ts` for its empty lines |
| Formatting set at a caret applies to what is typed next | `demo:browser`. By hand: also to text composed with an input method |
| The toolbar shows what the text has, and when it differs | `demo:browser` and `format.test.ts`. Inherited formatting: `crates/deckify-engine/tests/format.rs` |
| Command with B, I and U | `demo:browser`, on macOS. Control on Windows and Linux was not tried |
| Colours from the theme or free. A theme colour is saved as one | `demo:browser` sets both. `crates/deckify-engine/tests/format.rs` checks the file, and the colours a slide or layout renames |
| A line made with Enter, or cleared, keeps the look the file gave the text | `crates/deckify-engine/tests/format.rs`. In PowerPoint 16.118, on 2026-12-29, 19 edited copies of 10 decks read as the engine reads them, with the comparison of `powerpoint_check.py` |
| Enter gives the same line before a deck is saved and after it is opened again | `crates/deckify-engine/tests/format.rs`, for every line of four decks after seven kinds of edit |
| Inherited formatting can be turned off | `crates/deckify-engine/tests/format.rs` |
| An agent can do the same | The command and the inspection are what the tests above use |
| Only what was asked for changes | `crates/deckify-engine/tests/format.rs`. `fixtures.rs` formats every paragraph of all 26 decks, and reads the same look after reopening |
| People can format together | `crates/deckify-engine-yrs/tests/format.rs` runs every row of D2's table. `pairs.rs` runs 8,649 pairs of edits. `demo:browser`, with two tabs: both format one word, and one types before the word the other is colouring |
| Undo takes back one's own formatting | `demo:browser`, and `crates/deckify-engine-yrs/tests/format.rs` |
| PowerPoint opens the export and reads the same formatting | `python3 scripts/powerpoint_check.py`, PowerPoint 16.118, on 2026-12-29: 175 copies of the 26 decks, none failed. 23 of them are the formatted copies, one for each deck with text to format. The engine changed after that run. It writes 145 of the 175 files as before, byte for byte. The other 30 now format the line's end too, and passed again |
| Every check passes | `moon run demo:browser` and `moon check --all` |

Safari and Firefox were not tried.

The PowerPoint check formats and compares the first paragraph of each shape. It also fails when PowerPoint gives the look of only some of it. That was added after the full run, and the formatted copies passed again with it.

PowerPoint's scripting limits two of its comparisons:

- **Size, in text that shrinks to fit its shape.** PowerPoint gives the size after shrinking, and the inspection before. The check accepts a smaller size there. 12 shapes in four decks read smaller.
- **Colour and underline, on a link.** PowerPoint gives the formatting saved on the link, and the inspection how the link is drawn. The check leaves them out. By hand, on two decks: PowerPoint gives what was set.
