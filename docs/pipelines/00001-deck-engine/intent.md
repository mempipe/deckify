---
status: in-progress
---

# Deck engine

## Problem

Mempipe holds PowerPoint decks, and nothing Mempipe owns can open one, change it and write it back.

- Mempipe reads a PPTX through Docling, for its reading view and its docmap. Docling extracts the text and where it sits on each slide. It cannot edit a deck or write one.
- A PPTX's original tab in Mempipe shows that the file type has no preview.
- An agent that wants to change a deck has no engine to ask. It can only rewrite the file's XML itself, with nothing to say what it may safely change or to keep what it did not understand.

docxify does this for DOCX. Its engine opens a DOCX into a document that can be walked, keeps what it does not understand, and applies edits as commands that apply whole or are refused. Its replica keeps the editing state in Yrs, so several people edit one document and reach the same result. Mempipe derives a DOCX's docmap from that engine and shows a DOCX's original through its editor.

On 2026-12-06 the operator decided to build the same for PPTX, as a project named deckify. It follows docxify's philosophy:

- It is built for agents first.
- Its engine parses a deck into an intermediate representation.
- Editing goes through a deck replica, which keeps its state in Yrs and is a first-class part of the design.
- Replicas sync their state.

For this first pipeline the operator chose three kinds of edit: text, shapes and slide order.

## Proposed outcome

The outcome is true when:

- **The engine opens a PPTX into a document that can be walked.** It holds the presentation and its slides in order. Each slide names its layout, the layout its master, and the master its theme. A slide holds its shapes, placeholders, pictures, groups and tables, with their position and size, and their text as paragraphs and runs.
- **Nothing is dropped.** Every node is editable, read-only or opaque. What the engine does not model is kept as read-only or opaque. A deck exported with no edit copies every part it did not change, in the tested cases.
- **An agent can use it without reading the source.** A command line opens a deck, prints its inspection as JSON, applies commands given as JSON, and writes the result. The inspection says what each node is and whether it can be edited. A refused command says why. The inspection and the commands have a schema generated from the engine's own types.
- **Node IDs are stable.** The same bytes give the same IDs.
- **An edit is a command that names a node by ID, and applies whole or is refused.** These are built:
  - typing and deleting text, and splitting and joining paragraphs, in a shape or a placeholder;
  - moving and resizing a shape;
  - adding, deleting and reordering slides.

  The operator accepted these limits for this pipeline on 2026-12-06. The spec's D6 and its Deferred section say what each waits for.
  - A table is moved and not resized. A frame that states only an offset or only a size is neither moved nor resized.
  - Slides are not reordered in a deck that has sections.
  - A slide is not deleted while a shown slide links to it, or while a custom show names it.
- **Every edit goes through a deck replica,** including when one person edits alone. The replica keeps the editing state in Yrs.
- **Replicas converge.** Two replicas started from one PPTX can each edit, exchange updates in either order, and show the same deck. The spec lists the cases where two edits meet, and each is checked. They include at least:
  - two people typing in the same shape;
  - one person moving a shape while another edits its text;
  - two people reordering the same slides;
  - one person deleting a slide that another is editing.
- **A person's undo takes back their own change** and leaves everyone else's. Undo is Yrs's own for now. The operator accepted on 2026-12-06 the three cases where that differs, which the spec's D7 lists under "Taken for now".
- **State syncs.** A replica sends its state, and the updates another replica lacks given that replica's state vector. A replica that joins from a saved state, or applies the updates it lacked, shows the same deck as the others.
- **The edited deck exports as a PPTX** that passes package validation and that PowerPoint opens without offering to repair it, in the tested cases.
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- Agents that read and change decks, first Mempipe's.
- Mempipe, which reads a PPTX through Docling today. It could later derive a PPTX's docmap from this engine, as it derives a DOCX's from docxify's. That change is Mempipe's, not this pipeline's.
- People who build on deckify. Nothing consumes it yet, and it is not published to a registry.

## Constraints

- **docxify's philosophy holds.** In particular:
  - Keep what the file holds. An untouched part or subtree is written back from its source bytes ([docxify 00001 D1](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00001-docx-engine-core/spec.md)).
  - A command applies whole or is refused, and a refusal changes nothing ([docxify 00001 D2](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00001-docx-engine-core/spec.md)).
  - The operator's requirement for shared editing stands: "Shared state may contain conflicting choices. Every client must interpret them consistently into usable output, without automatic repair writes." ([docxify 00002 D1](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00002-docx-engine-replica/spec.md))
  - Meaning is stated, never guessed back from neighbouring nodes ([docxify 00002 D2](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00002-docx-engine-replica/spec.md)).
- **The replica is part of this pipeline,** not a later one.
- **This pipeline draws nothing.** Rendering slides, WebAssembly bindings and a browser editor come in later pipelines. The first of those is a deck's original tab in Mempipe, view-only.
- **Never claim lossless round-tripping or correct merges** beyond what the tests cover.
- **PowerPoint is the reference** for what a deck means and how it behaves.
- **Fixtures say where they come from.** Generated decks are made by a script in the repository. Real-world decks name their source and license.
- **Do not copy implementation code from third-party editors.** Dependencies must be compatible with this repository's source-available license.

## Open questions

None about the requested outcome. How deckify shares code with docxify, the crates' names and the repository's tooling are implementation decisions for the spec.
