# Deck engine: decisions

docxify is the DOCX engine this one follows. Where this spec says "docxify 00001 D1", it means that decision in [docxify's pipelines](https://github.com/mempipe/docxify/tree/main/docs/pipelines).

## Set by the operator

These are not the builder's to change.

- 2026-12-06, project: the engine is for PPTX and is named deckify.
- 2026-12-06, shape: it follows docxify's philosophy. It is built for agents first. The engine parses a deck into an intermediate representation. Editing goes through a deck replica that keeps its state in Yrs. Replicas sync their state.
- 2026-12-06, first edits: text in shapes and placeholders, moving and resizing shapes, and adding, deleting and reordering slides.
- 2026-12-06, approval: the operator approved the intent and asked for the build to start.
- 2026-12-06, names: every crate is named `deckify-*`, not `deck-*`.
- 2026-12-06, slide edits left out: for this pipeline the operator accepted that slides cannot be reordered in a deck with sections, and that a slide cannot be deleted while a shown slide links to it or a custom show names it. The Deferred section says what each waits for.
- 2026-12-06, undo: undo is Yrs's own for now. The operator accepted the three cases under "Taken for now" in D7 on that basis.
- 2026-12-06, decisions: the operator approved D1 to D11.
- 2026-12-06, the PowerPoint check: it compares a table's offset and not its size. A deck written by Google Slides states a size for each table that its grid does not have. What the inspection should report for a table is [issue 5](https://github.com/mempipe/deckify/issues/5).
- 2026-12-06, embedded objects: moving or resizing one leaves a second picture in PowerPoint. The operator asked for it to be filed and fixed later, as [issue 4](https://github.com/mempipe/deckify/issues/4).
- 2026-12-09, done: the operator confirmed the outcome, with issue 4 tolerated.

## The repository

### D1 — Three crates

| Crate | Holds | Depends on |
| --- | --- | --- |
| `deckify-engine` | The package, the document model, the commands, the reading rules, export and validation | No CRDT library |
| `deckify-engine-yrs` | The replica: shared state in Yrs, sync and undo | `deckify-engine`, `yrs` |
| `deckify-cli` | The command line, as the binary `deckify` | Both |

The operator set the `deckify-` prefix. The rest of each name follows docxify's `docx-engine` and `docx-engine-yrs`, so a reader of one repository finds the same part in the other. The contracts are named after the engine crate: `deckify-engine.inspect/1` and `deckify-engine.yrs/1`.

The command line is its own crate because the intent sends every edit through a replica. A command line inside `deckify-engine` could not edit without making the core depend on Yrs.

### D2 — The package layer is copied from docxify, not shared

`deckify-engine` starts from a copy of three docxify files at commit `a20ea2785086736a422d7d5ed9ea765fef147a14`: `package.rs`, the namespace-neutral helpers of `xml.rs`, and `validate.rs`. The Word-specific parts are replaced: the relationship constants, the main content types, and the check that a package is a Word document. Export's loop over the ZIP entries follows docxify's `export.rs`. Both repositories are Mempipe's and carry the same license.

A shared crate was the other choice. It is not taken now, for these reasons:

- The copied code is about 600 lines, and about a third of it changes for PresentationML.
- docxify's three crates are synced from a prototype as whole directories (docxify 00001 D4). A shared crate would have to be extracted there first, in a repository this pipeline does not own.
- deckify is private and docxify is public. A git dependency from one to the other ties their releases together before either has a consumer for the shared part.

What would overturn this: a DrawingML layer that both engines need. docxify shows text boxes, shapes, charts and SmartArt as empty boxes today. When one of the two projects models DrawingML shapes for the other's benefit, that layer and the package layer below it should move to one crate.

### D3 — The tooling is docxify's

- proto installs moon. `rust-toolchain.toml` pins Rust 1.100.0 with Clippy and rustfmt, as docxify does.
- moon runs three tasks in every crate: `format`, `lint` and `test`. `moon check --all` is the one command the intent asks for.
- `test` runs in release, as docxify 00001 D6 does. deckify's tests enumerate concurrent edits, and those runs dominate.
- The crates use edition 2024. docxify stays on 2021 only because its crates were written for it.
- `yrs` is pinned to exactly `0.28.1`, the version docxify measured.
- `zip` uses only DEFLATE through the pure-Rust backend, so the core can later build for `wasm32-unknown-unknown` with no C toolchain.

No task checks the WebAssembly build. This pipeline ships no bindings. The check arrives with the pipeline that does.

## The engine

### D4 — Keep what the file holds

- **The original package stays in memory, and the model points into it.** That is the compressed ZIP and the decoded text of each part the engine parses: the presentation, the slides, the layouts, the masters, and their relationships.
- **The base is immutable.** Opening a PPTX gives a base. Every deck a person sees is read from the base and the shared state in D7. Nothing edits the base.
- **Every node is editable, read-only or opaque,** and the inspection gives the reason for the last two.
  - Editable: a slide, and on a slide a shape, picture, connector, group, table frame or graphic frame, and the paragraphs of a shape's text.
  - Read-only: layouts, masters and themes, the text of a table, a field, a line break, and a text body that declares namespaces below itself.
  - Opaque: anything else in a shape tree or a paragraph. It keeps its source bytes.
- **Export splices.**
  - With no edit, export returns the original bytes.
  - A part that no edit reaches is copied as its compressed ZIP entry.
  - In an edited slide, only the changed paragraphs and the changed offset and size values are written anew. A frame the slide already states keeps its elements, and only the values of `x`, `y`, `cx` and `cy` are replaced.
  - An edited paragraph keeps its source start tag and properties. A source run whose text is unchanged is copied whole.
- **Export derives package changes from the slide list.** Adding and deleting slides change parts, relationships and content types. Export works them out from what the state reads to. This departs from docxify 00001 D1, where no command adds or removes a part. The intent binds deckify to the first sentence of that decision, not to this one, and slide commands cannot exist without it.
  - A new slide gets a part name, a relationship ID and a slide ID that the source does not use. A slide ID that a section names counts as used, even when its slide has gone, because a section list is left as the file has it (D6).
  - A deleted slide's part goes, with its relationships. So does every part that only the deleted slides reached, such as its notes and its pictures. A part that was unreachable in the source stays.
- **Strict OOXML and packages that are not presentations are refused at open.** So is a presentation whose slide IDs repeat.
- **`docProps/app.xml` is not updated.** Its slide count and titles can go stale after slides are added or deleted. Nothing reads it to open a deck.

### D5 — A node ID names what a node is

IDs are short paths, not numbers handed out in import order:

| Node | ID | Where the name comes from |
| --- | --- | --- |
| Source slide | `slide:256` | Its `p:sldId` ID in the presentation part |
| Created slide | `slide:7.12.0` | The client, its Yrs clock when the batch started, and how many slides the batch had added before this one |
| Shape on a slide | `slide:256/shape:3` | Its place among the slide's shapes in document order, groups included |
| Paragraph | `slide:256/shape:3/p:0` | Its place in the text as read now |
| Run, break, field | `slide:256/shape:3/p:0/r:1` | Its place in the paragraph as read now |
| Master, layout, theme | `master:1`, `layout:2`, `theme:1` | Import order |

- **The same bytes give the same IDs.** Nothing in an ID depends on memory layout or on the order of edits.
- **A slide or shape keeps its ID through every edit, on every replica.** Reordering a slide does not rename it. An agent can inspect once and send several commands.
- **Paragraph and run IDs are places in one view.** They change when text before them is split or joined. A command names them in the view its author sees, as in docxify.
- **An exported deck is a new file.** A created slide gets a source ID when the export is opened again.

docxify numbers nodes in import order. Paths are chosen here because a deck's containers have natural names, and a number would hide them from an agent.

### D6 — An edit is a command that applies whole or is refused

A command is JSON with a `type`. A batch of commands applies whole or not at all. Each command in a batch names nodes in the view the one before it left, so a batch can add a slide and then fill it, under the name D5 gives a created slide. A refusal names the command, the node and the reason, and leaves the shared state and the undo history untouched.

| Command | What it does |
| --- | --- |
| `insert_text` | Puts text at an offset in a paragraph |
| `delete_text` | Removes a range of one paragraph |
| `split_paragraph` | Ends a paragraph at an offset and starts a new one |
| `join_paragraphs` | Joins a paragraph with the one after it |
| `move_shape` | Sets a shape's offset |
| `resize_shape` | Sets a shape's size |
| `add_slide` | Adds a slide from a layout, after a named slide or first |
| `delete_slide` | Removes a slide |
| `move_slide` | Puts a slide after a named slide or first |

- **A place in text is a paragraph's ID and an offset in Unicode scalar values.** The offset indexes the paragraph's `text` in the inspection. A line break is one newline there. A field or an opaque inline is one U+FFFC.
- **Typed text states its formatting.** It takes the run properties of the character before it, or of the first character at offset zero, or the paragraph's end properties when the paragraph is empty. The engine works this out from the author's view and writes it with the text.
- **A split copies the paragraph's properties to the new paragraph. A join keeps the first paragraph's properties.** PowerPoint does the same on Enter and on Backspace at a paragraph start.
- **Offsets and sizes are in EMU, in the coordinate space the file stores them in.** For a shape inside a group that is the group's child space.
- **A placeholder that takes its frame from its layout gets its own frame when it is moved or resized.** The part not named by the command is the inherited value. A move is refused when no size can be found to keep.
- **A shape with a frame element takes nothing from its layout.** PowerPoint reads a missing offset or size as zero, and an empty frame element as all zeros (D11). The engine reads the same, and refuses to set a frame that does not state both.
- **A table can be moved and not resized.** PowerPoint sizes a table from its columns and rows, and ignores the size its frame states (D11). Resizing a table is a table edit, and waits for the pipeline that edits tables.
- **The inspection says which half of a frame no command can set.** An editable shape's frame carries `move_locked`, `resize_locked` or both, each with the reason the command would be refused for. A frame that states half of itself carries both, and a table's carries `resize_locked`. A frame that can be set carries neither.
- **`add_slide` adds a new slide from a layout the deck already has.** The slide gets one placeholder for each of the layout's, apart from date, footer and slide number, which is what PowerPoint adds. Duplicating a slide is not built.
- **A shape with no text body gets one on its first typed character.**

Refused, each with its reason:

- A command on a read-only or opaque node, or on a node that is not in the view.
- Text holding a character XML cannot carry, or a line ending. A split is its own command.
- A range or offset outside the paragraph.
- A negative size.
- Deleting a slide that a slide in view links to.
- Reordering slides in a deck that has sections.
- Deleting a slide that a custom show names. A custom show lists slides by relationship, so the list would name a relationship the export removed.

**Sections are left as the file has them.** A section lists its slides by ID in the presentation part, and the engine does not rewrite that list. What PowerPoint does with the stale list decides what is allowed (D11):

| Edit | What PowerPoint shows | Allowed |
| --- | --- | --- |
| A slide added after another | The new slide in the section of the slide before it | Yes |
| A slide added first | The new slide in the first section | Yes |
| A slide deleted | The rest, in their sections | Yes |
| The last slide of two moved first, each in its own section | The moved slide in the first section, and the other slide in the second | No |

The last row is why a reorder is refused: a slide nobody moved changed section. See Deferred.

### D7 — The shared state and how it is read

Binding: any later pipeline that adds a command or a shared fact.

The requirement in it is the operator's, from docxify 00002 D1: "Shared state may contain conflicting choices. Every client must interpret them consistently into usable output, without automatic repair writes."

A later pipeline is in violation if a reader writes to the shared state, if a command's write leaves its meaning to be worked out from neighbouring content, or if two replicas holding the same facts can read different decks.

What would overturn this: a case where every reading rule that needs no repair write loses content that no edit was over.

**The facts.** Replicas add facts and never rewrite them. Each fact is keyed by a node ID from D5.

| Fact | Shape | Kind |
| --- | --- | --- |
| A text body's content | A sequence per shape. Each item is a character with its formatting basis, a paragraph mark with its properties basis, or a source inline kept whole | Sequence |
| A shape's offset | One value per shape | One value at a time |
| A shape's size | One value per shape | One value at a time |
| A slide's position | One sort key per slide | One value at a time |
| A slide's removal | One entry per delete command | Holds several |
| A created slide | The layout it was made from, under the new slide's ID | Written once |

**The reading rules.**

- **A sequence** merges as Yrs merges a sequence. Concurrent insertions at one place both stay, in an order every replica agrees on.
- **A key with one value at a time:** the latest write holds. Of two made at the same time, one holds, the same for everyone.
- **A key that holds several:** all of them hold.
- **A basis is stated and never changes.** A character names the source run or the source paragraph whose properties it takes. A paragraph mark names the source paragraph whose properties it copies. Runs are not stored. Export makes a run of each stretch of characters with one basis.
- **Offset and size are separate facts,** so a move and a resize made at the same time both hold.
- **A source slide's position is derived from its place in the file until someone moves it.** Slides are shown in the order of their sort keys. Two slides with one key are ordered by ID.
- **A slide is shown unless a removal names it.** A removed slide stays shown while a shown slide links to it, and the reading reports that it was held. Its removal stays stored and takes effect when the last link goes.
- **Facts about a slide that is not shown stay stored.** They show again if the removal is undone.
- **A fact that no command could have written is not read.** That is an offset or a size for a frame that cannot be set (D6), and text for a read-only text body. It stays stored. The reading and the export both leave it out, so they agree. A value of the wrong shape is different: the state is reported as damaged.

Unless a row gives a sequence, the two edits happen concurrently and then sync.

| # | Before | Alice | Bob | All replicas display | Stays stored |
| --- | --- | --- | --- | --- | --- |
| 1 | A shape reads `abc` | Types `X` after `a` | Types `Y` after `b` | `aXbYc` | Both insertions |
| 2 | A shape reads `abc` | Types `X` after `c` | Types `Y` after `c` | `abcXY` or `abcYX`, the same for both | Both insertions |
| 3 | A shape reads `abcde` | Deletes `bcd` | Types `Z` between `c` and `d` | `aZe`, with the basis Bob stated | Three removals, and `Z` |
| 4 | One paragraph | Splits it at a place | Splits it at the same place | Three paragraphs, the middle one empty | Both marks |
| 5 | Two paragraphs | Joins them | Types in the second | One paragraph holding Bob's text | The removed mark, and the text |
| 6 | A shape with text | Moves the shape | Edits its text | The shape at Alice's offset with Bob's text | Both |
| 7 | A shape | Moves it | Resizes it | Alice's offset and Bob's size | Both |
| 8 | A shape | Moves it to one place | Moves it to another | One of the two offsets, the same for both | The offset that holds |
| 9 | Slides `A B C D` | Moves `A` last | Moves `B` last | `C D A B` or `C D B A`, the same for both | Both positions |
| 10 | Slides `A B C` | Moves `A` after `B` | Moves `A` last | `B A C` or `B C A`, the same for both | The position that holds |
| 11 | Slides `A B C` | Moves `C` first | Moves `A` last | `C B A` | Both positions |
| 12 | Slides `A B` | Deletes `B` | Types in a shape on `B` | `A` | The removal and the text. If Alice undoes, `B` shows with Bob's text |
| 13 | Slides `A B` | Deletes `B` | Deletes `B` | `A`. If Alice undoes, still `A` | Both removals, then Bob's |
| 14 | Slides `A B` | Deletes `B` | Moves `B` first | `A` | The removal and the position. If Alice undoes, `B A` |
| 15 | Slides `A B` | Adds a slide after `A` | Adds a slide after `A` | Four slides, with both new ones between `A` and `B` in one order for both | Both slides |
| 16 | Slides `A B C`, and `A` links to `C`. Bob has deleted `A` | Deletes `C` | Undoes his deletion of `A` | `A B C`, with `C` reported as held. When `A` is deleted again, `B` | The removal of `C` |
| 17 | A shape reads `abc`. Both type, then sync | Undoes | Nothing | `abc` with Bob's text only | Bob's insertion |

What the tests cover:

- **Every row** runs in `crates/deckify-engine-yrs/tests/contract.rs`, on `fixtures/generated/contract.pptx`, and row 16 on `links.pptx`.
- **Each row runs with four replicas.** Alice and Bob each open the file on their own. Cara joins from what Alice saved and only receives. A fourth joins after the edits, from what Bob saved.
- **Each row runs under three deliveries to Cara:** Alice's update first, Bob's first, and every update twice.
- **Each run compares** the four decks and the four exported files byte for byte, validates the export, and opens it again.
- **Where a row permits two outcomes,** either passes, and every replica must agree.
- **A bounded enumeration** in `tests/pairs.rs` runs every ordered pair from 27 single edits on the same deck. Each pair runs under the three deliveries, with no undo, with Alice undoing after the sync, and with Bob undoing after it: 6,561 runs, each checked as a row is. After an undo it also checks that the deck shows what the other person's edit alone would have made, apart from the first two cases below.

This says nothing of longer decks or longer histories.

Taken for now. All three are what Yrs's undo does, and the other choice means undo cannot be Yrs's own. The operator accepted them on 2026-12-06, because undo is to stay Yrs's own for now.

- **Text that two people both deleted comes back when one of them undoes.** docxify 00002 D1 takes the same. A slide is different, because each removal of a slide is its own fact (row 13).
- **When two people set the same value and the one whose value holds undoes, the value returns to what it was before either,** not to the other person's. This applies to a shape's offset, a shape's size and a slide's position.
- **An undo whose step left nothing to take back moves on to the step before it.** That happens to the person whose value did not hold.

**The cost of stating a basis per character.** The seed took about 8 bytes per character on the fixtures: 1,035 bytes for the 108 characters of `python-pptx.pptx`. At that rate a deck of 100 slides with 300 characters each seeds about 250 KB. No deck of that size was measured.

### D8 — The core prepares, and the replica commits

- **The core has one editing model and no CRDT.** `deckify_engine::State` is a plain snapshot of the facts in D7. `read` turns a base and a state into a deck. `prepare` checks a batch of commands against a private copy of the state and returns the writes they need. `export` turns a base and a state into a PPTX.
- **The replica is an adapter.** `deckify_engine_yrs::Replica` keeps the facts in Yrs, takes a snapshot, asks the core to prepare, and commits the writes in one Yrs transaction. It then reads the snapshot again from Yrs, so the view comes from the stored facts and never from the prediction.
- **There is no headless editor.** The intent sends every edit through a replica. The core's tests drive `prepare` and `read` directly.
- **Every replica seeds itself.** The seed is the text of every editable text body, written as Yrs client 0 in a fixed order. Two replicas opened from the same bytes write the same seed, item for item, so they can exchange updates without one having saved for the other. Client 0 is reserved, and a replica refuses it.
- **A client is a number from 1 to 2^53 − 1.** Yrs keeps 53 bits of a client and drops the rest, so two larger numbers could write as one client and never converge. A replica refuses a number outside the range. Keeping the clients of one session distinct is the caller's job.
- **The seed names its format and its base.** The format is `deckify-engine.yrs/1`. The base is the SHA-256 of the PPTX. Joining from a saved state checks both and refuses a mismatch. An update on its own carries neither, so the transport must keep replicas of different bases apart. docxify has the same limit.
- **Sync is Yrs's.** A replica gives its whole state, its state vector, the update another state vector lacks, and its own unsent changes. It takes any update, in any order, any number of times.
- **Undo is Yrs's undo manager over this replica's writes.** One batch is one step. Updates from others are not tracked.
- **Every command rebuilds the view.** The cost is proportional to the deck, not to the edit. Nothing draws from the view yet, so nothing needs the incremental redraw docxify has. That waits for the editor.

### D9 — The command line and its schema

| Command | Prints | Exit |
| --- | --- | --- |
| `deckify inspect <deck>` | The inspection as JSON | 1 when the deck cannot be opened |
| `deckify apply <deck> <commands> --out <deck>` | What each command made, as JSON | 1 on a refusal, and nothing is written |
| `deckify validate <deck>` | The validation report as JSON | 1 when the package is not valid |
| `deckify schema` | The JSON Schema of everything above | |

- `<commands>` is a file holding a JSON array, or `-` for standard input.
- `apply` opens the deck in a replica, applies the batch, exports, and validates the export before writing it. An export that fails validation is an engine defect. It is reported, and nothing is written.
- `apply` names what each command made by its ID in the written deck. The written deck is a new file (D5), so a slide added in this run is named as the next `inspect` will name it.
  - A paragraph is named by where it ended up. A later command in the batch that splits or joins text before it moves it, and the name follows.
  - A slide that a later command deleted, and a paragraph that a later command joined to the one before it, are reported as null.
- The command line's replica is client 1 and starts at clock 0, so within one `apply` the slides a batch adds are `slide:1.0.0`, `slide:1.0.1` and so on. The schema says so beside the commands.
- Errors are JSON on standard error, as `{"error": {...}}` with a `code` an agent can branch on and a `message` a person can read. A refusal's code is its kind, such as `unknown_node`, and it carries the command's place in the batch.
- The schema is generated by `schemars` from the Rust types that the JSON is read into and written from. It is printed on demand and not checked in, so it cannot drift from the code.
- The inspection names its contract, `deckify-engine.inspect/1`.

The command line does not keep a session between runs. Each `apply` starts from a file and ends with a file. A long-lived agent that shares a session uses the replica as a library, until bindings exist.

### D10 — Fixtures

- **Generated decks** are written by `cargo run -p deckify-engine --example make_fixtures` into `fixtures/generated/`. Each is hand-written OOXML with fixed ZIP timestamps, so the output is reproducible. A test fails when a checked-in fixture differs from what the generator writes.
- **Real-world decks** live in `fixtures/real-world/`, with a [README](../../../fixtures/real-world/README.md) naming each file's producer, source and license. Four were written by PowerPoint and come from Open-Xml-PowerTools under the MIT license. One is written by python-pptx from a script in that directory. Fourteen public-domain decks from Zenodo were added after the pipeline's build.
- **A test runs every fixture** through open, inspect and export with no edit. It then makes each edit the deck allows, one at a time: every shape moved and resized, every paragraph typed in, split, emptied and joined, every slide moved and deleted, and a slide added from every layout. An edit the engine refuses is skipped. Each export is validated and opened again, and must show the same slides and text as the engine read before it exported.
- **The generated fixtures are hand-written to the format's definition.** PowerPoint opens each of them (D11).

### D11 — PowerPoint is asked directly

`scripts/powerpoint_check.py` settles what PowerPoint accepts and how it reads a deck. It needs macOS with PowerPoint installed, so it is not part of `moon check --all`.

- **What it does.** For every deck under `fixtures/`, it writes the original and up to five edited copies with the `deckify` command line, and opens each in PowerPoint through AppleScript.
  - `text`: in every editable text body, a join, a deletion, typed text with an accent, an emoji and `<&>`, and a split.
  - `frames`: every shape moved and resized, where the inspection says a command can (D6).
  - `slides`: a slide added from each of the first six layouts, and the last slide moved first.
  - `slides-then-edits`: the `slides` deck opened again, with the text and frames of its slides edited, added slides included, and its last slide deleted.
  - `all`: the first three in one batch.
- **A refused command is reported.** When the engine refuses a batch, the script tries each command after the ones it kept, leaves out the ones the engine refuses, and prints how many. A variant is skipped only when nothing is left. Any other failure of the command line, such as an export that does not validate, ends the check with the error.
- **What fails a deck.** PowerPoint does not open it within the time limit, which is what a prompt to repair or an error looks like to the script. Or PowerPoint reads a slide count, a top-level shape's frame or a shape's text that differs from `deckify inspect` of the same file. A table is compared by its offset only, because PowerPoint ignores the size its frame states (D6).
- **The check can fail.** A copy of a good deck with one slide ID repeated did not open.
- **PowerPoint is restarted after a deck it does not open,** by force when it has stopped answering. On one run PowerPoint stopped answering part way through, for a deck it opened on the next run. Why is not known.
- **Result on 2026-12-06:** 63 decks, each opened with no prompt and read the same as the engine. That is every variant of every deck, apart from the three a deck cannot have: `empty.pptx` has no text and no frames, and the chart deck has no editable text. The engine refused no command the script sent.
- **Result on the fourteen public-domain decks, 2026-12-06:** 84 decks, each opened with no prompt. 81 read the same as the engine. The three copies of `zenodo-5007775-ole-figures.pptx` that move or resize a shape read differently, which is [issue 4](https://github.com/mempipe/deckify/issues/4). Until it is fixed, a run over every fixture reports those three and ends as failed. No single run has covered all 147.

It changed three things, each recorded in D6: a frame element that states half of itself reads as zero where it is silent, a table's frame size is ignored, and decks with sections accept added and deleted slides.

What it does not cover:

- Shapes inside groups, a table's cells, and paragraphs that hold a field are not compared.
- It compares what PowerPoint reads, not what it draws.
- It ran on one PowerPoint, on macOS.

PowerPoint is sandboxed and asks for access to each file outside its own container, one prompt a file. The script writes its decks under PowerPoint's container folder and removes them afterwards.

## Deferred

Each of these waits for the condition named.

### Part of the intent's outcome

The intent says that adding, deleting and reordering slides are built, and that a person's undo takes back their own change and leaves everyone else's. The build falls short of that in the cases below. Deferring part of the outcome is the operator's decision. The operator accepted each case for this pipeline on 2026-12-06, and the intent's outcome now carries them.

- **Reordering slides in a deck with sections** is refused (D6), for every slide of such a deck. It waits for the engine to rewrite the section list. The target is known: a moved slide joins the section of the slide before it, as PowerPoint does for an added one.
- **Deleting a slide that a shown slide links to** is refused (D6). No command removes a link, so such a slide can go only after every slide that links to it. It waits for a rule on what a link to a deleted slide becomes.
- **Deleting a slide that a custom show names** is refused (D6). It waits for the engine to rewrite the custom show list.
- **Undo differs from the intent in three cases,** listed under "Taken for now" in D7. Each is what Yrs's undo does. The other choice is an undo that is not Yrs's own.

### Outside the intent

- **Text in tables.** It is walked and read-only. It waits for the pipeline that edits tables.
- **Formatting commands.** A character's basis never changes in this pipeline. Bold and the like need ranges over the sequence, as docxify 00002 D3 has them, and D7 binds how they must be read.
- **Carets that follow content.** A replica gives no relative positions. They wait for the editor.
- **Rules for storing a shared session.** Nothing in this repository stores one.
- **Continuous integration.** Nothing runs the checks on a pull request. It waits for the operator to ask for it.
- **A smaller inspection.** Layouts and masters are read-only, and they were 83% and 82% of the inspection of the two decks measured. The operator left the inspection as it is on 2026-12-06. It waits for the operator's review, in [issue 2](https://github.com/mempipe/deckify/issues/2), which has the measurements.
