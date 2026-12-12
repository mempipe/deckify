---
status: in-progress
---

# Browser editor

## Problem

deckify opens, edits and writes PPTX, and draws each slide, but only from the command line. Nobody can see a deck and edit it in a browser, alone or with others. docxify has such an editor for DOCX, `@mempipe/docxify-editor`, with a demo page and a collaboration server. Issue #21 tracks one for decks.

The engine already gives an editor most of what it needs:

- **Drawing.** `render` draws each slide as an SVG. Each shape is a group carrying its node ID, and its text is HTML inside the shape.
- **Editing.** Typing, deleting, splitting and joining paragraphs, moving and resizing shapes, and adding, deleting and moving slides are commands. A batch applies whole or is refused, with a reason. The inspection says which frame commands each shape refuses.
- **Editing together.** `deckify-engine-yrs`'s `Replica` opens a deck, joins one another replica saved, exchanges updates, applies commands, and undoes and redoes. It is the same set of operations docxify's replica has.
- **Writing.** `export` writes the edited PPTX.

What is missing is WebAssembly bindings for the replica, and the editor itself.

On 2026-12-12 the operator asked for an editor like docxify's, using what the engine supports today. The operator chose to build it in one pipeline: the bindings, the editor package and a demo, with editing together from the start.

## Proposed outcome

The outcome is true when:

- **The engine runs in a browser.** The replica builds for WebAssembly, with bindings that open, join, sync, inspect, draw, apply commands, undo, redo and export.
- **The editor shows a deck.** It lists the slides, and shows the chosen slide as the engine draws it.
- **A person edits on the slide.** They can type and delete text in a shape, split and join its paragraphs, move and resize a shape with handles, add a slide from a layout, delete a slide, reorder slides, undo and redo, and download the edited PPTX. A shape whose frame the engine refuses to set shows no handle for it. A refused edit says why, in the engine's words.
- **Several people edit one deck together** through a collaboration server, and every one of them ends with the same deck.
- **The editor is a package,** `@mempipe/deckify-editor`, that a host page can use, as `@mempipe/docxify-editor` is.
- **A demo page uses the package,** with the collaboration server, and opens the fixture decks.
- **The checks run in one command:** the crates' tests, formatting and lint, the WebAssembly build, and the package's and demo's checks that need no browser. Checks that drive the editor in a headless browser are scripts run by hand.

## Affected users and systems

- People who edit a deck in a browser.
- A host application that embeds the editor, such as Mempipe.

## Constraints

- **Only what the engine supports today.** The editor adds no command and no formatting control the engine lacks. Bold, a new shape, or a table edit waits for the engine.
- **The engine's commands and reading rules do not change.** The drawing may gain what the editor needs to find a node on the slide, without drawing differently.
- **Follow docxify's editor where it fits:** its package layout, its collaboration server and its checks.
- **Dependencies must be compatible with this repository's source-available license.** The Rust ones pass `cargo deny check licenses`.
- **The demo has no sign-in and no storage,** as docxify's has none.

## Open questions

- Should the package be published to npm in this pipeline, or only built?
- Should the editor be a React component, as `@mempipe/docxify-editor` is, or framework-free modules that a host wraps?
