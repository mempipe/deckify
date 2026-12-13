# Browser editor: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-12, the request: the operator asked for an editor like docxify's, using what the engine supports today, filed as #21. The operator chose one pipeline for the bindings, the package and the demo, with editing together from the start.
- 2026-12-12, approval: the operator approved the intent.
- 2026-12-12, React: the intent asked, "Should the editor be a React component, as `@mempipe/docxify-editor` is, or framework-free modules that a host wraps?" The operator chose a React component, as docxify's is.
- 2026-12-12, publishing: the intent asked, "Should the package be published to npm in this pipeline, or only built?" The operator chose to build it only. Publishing is a later release step.

## The engine

### D1 — The bindings return a refusal as a result, in the engine's words

Proposed: awaiting operator approval.

`crates/deckify-engine-wasm` follows `docx-engine-wasm`: a `DeckReplica` class over the replica, with structured results as JSON strings. `apply` returns `{"made"}`, or `{"refused", "message"}` when the engine refuses the batch. A refusal is an answer the editor shows in a toast, not a failure, so it does not throw. The message is the refusal's own text, as the command line prints it. Every other error throws.

The `wasm` task checks every crate for `wasm32-unknown-unknown`, including the CLI. The module is built with a `wasm` profile that favours size.

### D2 — The drawing marks each paragraph and where each inline starts

Proposed: awaiting operator approval.

The editor edits text where the engine draws it, so it has to turn a caret in the drawing into a paragraph and an offset, and back. Each drawn paragraph carries `data-paragraph`, its ID. Each run, field and line break carries `data-start`, where it starts in the paragraph's text. A field also carries `data-field`, since it is one character of the text whatever it shows. Nothing draws differently: the 112 fixture slides drew the same before and after once these attributes were removed.

### D3 — The schema does not require a field the deck leaves out

Proposed: awaiting operator approval.

`deckify schema` required four fields the inspection leaves out when they are empty or false: a deck's `held`, a frame's `inherited`, a shape's `children` and an inline's `text`. The editor's types come from the schema, so it read a missing `children` as present, and crashed. The fields are now marked `default`, which tells the schema they may be absent. Nothing serializes differently.

## The editor

### D4 — Text is edited where it is drawn, and each keystroke becomes engine commands

Proposed: awaiting operator approval.

Double-clicking a shape's text makes the drawn text editable. The editor cancels each `beforeinput`, turns it into commands for the selection, and applies them. The engine then draws the slide again, and the editor puts the caret back from where the commands left it. A composition, as with an input method, is let through, then drawn again from the engine and applied as one insertion.

- Typing inserts; Backspace and Delete remove the selection, or join paragraphs at an edge; Enter splits.
- Pasted lines become paragraphs: text may not hold a line ending. The text is inserted, then split from the end, so the earlier offsets hold.
- A line break within a paragraph needs a command the engine lacks, and the editor says so.
- When another shape changes, the editor restores both ends of the live selection. Leaving the shape ends browser editing so text cannot change outside the engine.
- Command or Control with Z undoes a change. Shift-Z or Y with the same modifier redoes it. These shortcuts use the same session history as the toolbar.

**Why not docxify's hidden ProseMirror.** docxify keeps a ProseMirror view per story because it lays text out itself, across pages. Here the engine draws the text, and a deck's text bodies are small, so editing the drawing directly needs no second model of the text.

### D5 — Handles take a shape's size from its drawn outline

Proposed: awaiting operator approval.

The engine outlines each frame it draws. The selection's box is that outline as the page shows it. A drag is in screen pixels: the slide's scale turns it into points, and the outline's size over the frame's turns it into EMU in the shape's own space, which is a group's child space for a shape in a group. A shape whose frame the engine refuses to set shows no handle for it.

A turned shape's box is drawn upright, around its turned outline, and a resize changes its unturned width and height. No fixture's turned shape needs more.

### D6 — The slide list shows pictures of the slides

Proposed: awaiting operator approval.

Each slide's drawing numbers its own clip paths, fills and masks from 1. Two drawings inline on one page would share those IDs, and one slide would take the other's fills. So only the slide being edited is inline; the list shows each slide as an image of its drawing. The engine's frame outlines are left out of the pictures, and hidden on the stage.

### D7 — Editing together works as in docxify's demo

Proposed: awaiting operator approval.

- Each person's replica is kept in step through a Y.Doc, which a Hocuspocus provider keeps in step with the server. What a change here wrote goes into the Y.Doc; an update from elsewhere goes into the replica, once per frame.
- The server seeds a room from its deck with client 1, which no browser takes. A room's name starts with the engine's shared-state format, so a server never mixes formats.
- Whoever has a room's key may change it; anyone else reads it, and the server drops what they send.
- The connection determines whether the session can edit. A host can show a read-only view without changing permissions for other views of that session.

Each person's name is shared, and the status bar lists who is in the deck. Other people's carets are not shown: the replica has no positions that stay beside the same text while others edit, as docxify's does.

## File format and distribution

### D8 — ECMA-376 is the primary specification

Binding: later pipelines that decide how the engine interprets or writes PPTX.

Overturns: 00001 D11 only as a source of authority for file semantics. The interoperability test stays.

On 2026-12-13 the operator replaced the reference rule in the [original intent](../00001-deck-engine/intent.md). Use [ECMA-376](https://ecma-international.org/publications-and-standards/standards/ecma-376/) for markup, packaging, compatibility and transitional features. Use PowerPoint as an interoperability test.

A later pipeline violates this decision if it settles a format rule from an application result alone. When a difference matters, cite the ECMA-376 part, edition and clause. The parts have separate publication dates. Record the observed behavior and the reason for any compatibility exception.

Existing decisions on [table borders](../00007-tables/spec.md), [embedded objects](../00008-embedded-object-frames/spec.md) and [table size](../00009-table-inspected-size/spec.md) still describe the engine. This editor leaves its reading rules unchanged.

What would overturn this: an operator decision to adopt a different primary specification.

### D9 — The browser carries its license notices

Proposed: awaiting operator approval.

The operator requires notices to accompany distributed material. The CLI and WebAssembly module share [one generated file](../../../crates/deckify-cli/NOTICES.md). The generator follows both dependency trees using [00010 D2](../00010-third-party-notices/spec.md). Either binary can include notices for crates used only by the other. The module exposes the file through `engine.notices()` so a host can display it even if it moves the binary.

The demo adds the license files of the npm packages esbuild bundles, the sample licenses and the project's license to `web/dist/NOTICES.txt`. It links to that file from the sample panel. The editor package itself imports its npm dependencies separately. A host that bundles them needs to include their notices too.

## What is not built

- **Other people's carets,** for the reason in D7.
- **A caret that stays beside its text while someone else edits the same body.** The caret is put back by paragraph and offset, and paragraph IDs are positions, so another person's split before it moves it.
- **A line break within a paragraph,** which needs an engine command.
