# Browser editor: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **WebAssembly bindings,** `crates/deckify-engine-wasm`, over the replica, after `docx-engine-wasm` (D1). A `wasm` task checks that every crate builds for the browser. Done.
2. **The drawing marks paragraphs and inlines** for the editor (D2). Done.
3. **The npm workspace and its tools:** Node.js and pnpm in `.prototools`, a pnpm workspace, and `wasm-bindgen-cli` at the version in `Cargo.lock`. Done.
4. **The package,** `packages/editor` as `@mempipe/deckify-editor`: the engine wrapper, wire types generated from `deckify schema`, the session, text editing (D4), and the `DeckEditor` component (D5, D6). Done.
5. **The demo,** `apps/demo`: a page using the package, the collaboration server (D7), and the fixture decks. Done.
6. **Checks:** the package's and demo's checks that need no browser in `moon check --all`, and a script that drives the demo in headless Chrome. Done.
7. **Standards and licensing.** Record the format reference (D8) and carry the engine, bundled JavaScript and sample notices to the browser (D9). Done.
8. **Editor corrections.** Check text entry and selection across redraws, keyboard history and resizing. Remove unused bindings and separate the component's view mode from the connection's permissions. Done.

## What is verified, and by what

| Outcome | Verified by |
| --- | --- |
| The engine runs in a browser | `editor:build` builds the module with its glue. `demo:fixtures`: every fixture deck opens through it in Node, every slide draws, and an unedited export is the deck's own bytes. The headless-Chrome check runs it in the page |
| The editor shows a deck | `demo:browser`: the list shows the deck's slides, and choosing one draws it |
| A person edits on the slide | `editor:test`: each text edit's commands against the real module, a refusal, and undo. `demo:browser`: typing, Enter and Backspace in a shape; dragging a shape by 40 by 20 pixels moves it by that; undo; a table shows no resize handle; adding and deleting a slide; a refused line break is said in a toast |
| Several people edit one deck together | `editor:test`: two sessions through Y.Docs end with the same export. `demo:collab`: sessions through the real server converge, undo takes back only one's own change, and the server drops what a viewer sends. `demo:browser`: two tabs share a room, a deletion and an undo reach both, and a link without the key is view-only |
| The editor is a package | `editor:build` compiles it with its declarations, and `editor:types` fails when the wire types are stale |
| A demo page uses the package | `demo:build`, and the checks above |
| License notices reach the browser | `cargo test --release -p deckify-cli --test notices` checks the shared file against both dependency trees. `editor:test` compares the module's notices with that file. `demo:browser` follows the link and checks for license text from each source |
| The editor preserves the live selection when another shape changes | `demo:browser` moves the caret with arrow keys, drags another shape in a second tab and checks where the next character lands. It also checks Home on a bullet, exiting text, keyboard history and resizing the window |
| The checks run in one command | `moon check --all` completed 25 tasks on 2026-12-13. `moon run demo:browser` passed 25 checks, including keyboard undo after choosing a slide |

The text tests, the schema test and the render test of D2 were seen failing before the code they check. The browser check found two faults before they were fixed: a double-click on a selected shape did not start editing, and a shape under another's selection could not be chosen.

Tried in headless Chrome only. Not tried in other browsers, on touch screens, or with an input method.
