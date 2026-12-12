# Browser editor: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **WebAssembly bindings,** `crates/deckify-engine-wasm`, over the replica, after `docx-engine-wasm`. A `wasm` task checks that every crate builds for the browser.
2. **The npm workspace and its tools:** Node.js and pnpm in `.prototools`, a pnpm workspace, and `wasm-bindgen-cli` at the version in `Cargo.lock`.
3. **The package,** `packages/editor` as `@mempipe/deckify-editor`: the engine wrapper, the session (alone or connected), and the `DeckEditor` React component, with the slide list, the slide, text editing, handles, the slide commands, undo and redo, download, and a toast for refusals.
4. **The demo,** `apps/demo`: a page using the package, the collaboration server, and the fixture decks.
5. **Checks:** the package's and demo's checks that need no browser in `moon check --all`, and scripts that drive the demo in headless Chrome.

## What is verified, and by what

Nothing yet.
