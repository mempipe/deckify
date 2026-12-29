# The demo

A browser editor for PPTX, built on the engine through its WebAssembly bindings. The editor itself is the package [`@mempipe/deckify-editor`](../../packages/editor/README.md), and this is a page that uses it. One person can edit a deck alone, or several can edit one together.

It is a demo. It has no sign-in and no storage, and it was tried in headless Chrome only.

| Path | What it is |
| --- | --- |
| `web/` | The page, the collaboration server, and two Node programs that check the editor |
| `scripts/` | A check that drives the demo in headless Chrome |
| `fixtures` | A link to the repository's `fixtures/` |

## Running it

`proto use` at the repository's root installs Node.js and pnpm. Then build the demo:

```bash
moon run demo:build
```

Then, from this directory:

```bash
node web/collab-server.ts                   # http://127.0.0.1:8767/
node web/collab-server.ts --host 0.0.0.0    # reachable from other devices
```

Open `http://127.0.0.1:8767/`. The page opens a sample alone.

**Licenses and notices** opens `web/dist/NOTICES.txt` for the browser bundle and samples. Keep it with the build. The [sample inventory](../../fixtures/real-world/README.md) records source licenses and their limits. Individual images and other content inside third-party decks have not been cleared for republication.

- Text in Calibri is drawn in Carlito where the browser does not have Calibri. The build copies Carlito from its Fontsource package.
- The panel lists the fixture decks. `?fixture=real-world/python-pptx.pptx` opens one by its path.
- Open a PPTX takes a deck from your computer.
- Share puts the open deck in a room on the server, and gives a link. Anyone with the link can edit; the same link without its `key` opens the deck view-only.

Anyone who can reach the port can read and edit every room on it, and make rooms.

## Editing

The editor edits only what the engine supports today.

- **Text.** Double-click a shape's text to edit it where it is drawn. Typing, Backspace, Delete, Enter and paste become engine commands; pasted lines become paragraphs. A line break within a paragraph needs a command the engine lacks, and the editor says so.
- **Formatting.** Set bold, italic, underline, size and colour from the toolbar, on the selected text or on a selected shape's whole text. At a caret, they apply to what is typed next. Press Command (Control on Windows and Linux) with B, I or U for the first three. A colour from the theme follows the theme.
- **Shapes.** Click a shape to select it. Drag it to move it, or drag a handle to resize it. A shape whose frame the engine refuses to set, such as a table's size, shows no handle for it.
- **Slides.** Add a slide from a layout, delete one, or drag a slide in the list to reorder the deck.
- **Undo and redo** take back and restore your own changes. Use the toolbar or press Command-Z (Control-Z on Windows and Linux). Add Shift to redo.
- **Download** writes the edited PPTX.

What the engine refuses is said in a toast, in its words.

## Checking it

From the repository's root, `moon check --all` runs the two checks that need no browser:

- `demo:fixtures`, `node web/node-demo.ts`: every fixture deck opens through the WebAssembly module in Node, every slide draws, and an unedited export is the deck's own bytes.
- `demo:collab`, `node web/collab-check.ts`: the server on a spare port, and sessions that edit together through it. Their edits reach each other and leave the same deck, undo takes back only one's own change, and the server drops what a viewer sends.

The third needs Google Chrome, so it is run by hand:

```bash
moon run demo:browser
```

It drives the built demo in headless Chrome. It checks typing, formatting from the toolbar and the keyboard, bullet positions, keyboard history, leaving text, dragging, resizing, selection handles after resizing the window, a locked table, adding and deleting slides, the unsupported line break notice and the licenses link. It checks that Carlito stands in for Calibri with PowerPoint's line breaks, and that no font is fetched where the browser has Calibri. Two editors share a room, check that a move preserves the other person's caret, format the same text in two ways and open a view-only link.
