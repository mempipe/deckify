---
status: draft
---

# Reusing slides and shapes

## Problem

`@mempipe/deckify-editor` is published, and an agent or a person can now edit a deck with it. They can do less than the decks they open ask of them.

The engine has nine commands. They change the text of a paragraph, move or resize a shape, and add, delete or reorder slides. The most common way to build a deck from an existing one is still missing:

- **A slide cannot be duplicated.** An agent that fills a deck from a template copies a slide, then changes its text. Today it can only add a slide from a layout. That slide has the layout's placeholders and none of the template slide's own shapes.
- **A shape cannot be deleted.** A copied slide often carries a shape the new slide does not need, such as a third bullet box or a sample picture.
- **Text in a table cannot be edited.** The engine reads it and refuses to change it ([00001 Deferred](../00001-deck-engine/spec.md#deferred)). The 19 real-world fixture decks hold 28 tables, and a filled-in table is often the reason a slide exists.

Measured at `9c3ad6f`: the engine reads every shape in the 19 real-world fixtures. 79 shapes are markup it does not model, mostly ink. Every other shape and slide is editable, yet the commands above cannot be applied to them.

## Proposed outcome

The outcome is true when:

- **A slide can be duplicated.** The copy goes after a slide the caller names, or first. It shows the same shapes, text, pictures and tables as the original, and it uses the same layout. Editing the copy leaves the original unchanged, and editing the original leaves the copy unchanged.
- **A shape can be deleted** from a shown slide, at any depth in a group.
- **Text in a table cell can be edited** with the text commands that edit a shape's text: insert, delete, split and join.
- **Each new command applies whole or is refused,** as every command is. A refusal names the command and says why.
- **The edited deck opens in PowerPoint without a repair prompt.** The interoperability check covers each new command.
- **Replicas converge** when several people use the new commands at once. Undo takes back a person's own change.
- **The editor offers each command:**
  - "Duplicate" in the slide list;
  - Delete on a selected shape;
  - typing in a table cell.
- **The checks run in one command,** `moon check --all`, and pass.

## Affected users and systems

- Agents that build decks from templates through the CLI or the engine.
- People who edit a deck in the browser editor.
- A host application that embeds the editor.

## Constraints

- **The engine's existing commands and reading rules do not change.**
- **Binding decisions from earlier pipelines apply,** including 00001 D7 on the shared state.
- **What the engine does not model is kept.** A duplicated slide keeps markup the engine does not model, as an exported deck does.
- **No new formatting.** Bold, font size and the like are separate work.

## Open questions

- A duplicated slide can carry parts that other parts point to, such as speaker notes, comments, a chart or an embedded object. Which of them does the copy share with the original, and which does it copy?
- What happens to a link, an animation or a transition that names a shape that was deleted?
