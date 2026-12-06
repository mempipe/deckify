# Deck engine: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Tooling.** proto, moon, the Rust toolchain, the workspace and three crates. Done.
2. **Open and inspect.** The package layer, the base, the deck model and `read`. Done.
3. **Commands and export.** `prepare`, the writes, and the spliced export with slide parts added and removed. Done.
4. **The replica.** The facts in Yrs, the seed, sync, undo, and the contract's rows. Done.
5. **The command line.** `inspect`, `apply`, `validate` and `schema`. Done.
6. **Fixtures.** The generator, the generated decks and the real-world decks. Done.
7. **Acceptance by PowerPoint.** Open edited decks in PowerPoint and see that it offers no repair. Done, with `scripts/powerpoint_check.py`. It changed how the engine reads a half-stated frame, refused resizing a table, and allowed adding and deleting slides in a deck with sections.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. Each line below names the test that checks one part of the intent's outcome. The PowerPoint check needs PowerPoint, so it is run by hand and not by moon.

| Outcome | Verified by |
| --- | --- |
| The engine opens a PPTX into a document that can be walked | `crates/deckify-engine/tests/open.rs` |
| Nothing is dropped, and a deck exported with no edit copies every part | `tests/export.rs`: `an_export_with_no_edit_is_the_original_bytes`, `an_edit_rewrites_only_the_part_it_reaches`, `reordering_rewrites_only_the_presentation_part`. `tests/fixtures.rs`: `every_deck_opens_validates_and_exports_unchanged` |
| An agent can use it without reading the source | `crates/deckify-cli/tests/cli.rs` |
| Node IDs are stable | `tests/open.rs`: `the_same_bytes_give_the_same_ids` |
| An edit is a command that applies whole or is refused | `crates/deckify-engine/tests/commands.rs`, and `a_refused_batch_changes_nothing_and_sends_nothing` in `crates/deckify-engine-yrs/tests/sync.rs` |
| Every edit goes through a deck replica | The command line edits only through `Replica`. `one_person_edits_through_a_replica_and_undoes_back_to_the_file` in `tests/sync.rs` |
| Replicas converge | `crates/deckify-engine-yrs/tests/contract.rs`, rows 1 to 17, and `tests/pairs.rs` |
| A person's undo takes back their own change | Rows 12, 13, 14, 16 and 17, and the undo runs of `tests/pairs.rs` |
| State syncs | `tests/sync.rs`, and the joiners in every contract row |
| The edited deck exports as a PPTX that passes package validation | Every export in the tests above is validated and opened again. `tests/fixtures.rs`: `every_deck_takes_each_kind_of_edit_it_allows` |
| PowerPoint opens the edited deck without offering to repair it | `python3 scripts/powerpoint_check.py`, run by hand on 2026-12-06: 63 decks opened with no prompt and read the same as the engine. The 96 of the public-domain decks added later also opened with no prompt, and three of them read differently (issue 4). The spec's D11 says what it covers |
| The checks run in one command | `moon check --all` |

The intent's outcome carries limits the operator accepted on 2026-12-06: the slide edits and the frames the engine refuses, and three undo cases. The spec's D6, D7 and Deferred section have each.

Checked once by hand, and not part of the checks:

- Four edited decks were opened with python-pptx 1.0.2, a second reader that is not PowerPoint. They came from `basic.pptx`, `empty.pptx` and `python-pptx.pptx`, after adding, deleting and reordering slides, typing, splitting a paragraph, and moving and resizing shapes. It read the slides, layouts, frames and text the engine had written.
- The seed's size and the time to open were measured on the fixtures. The spec's D7 has the numbers.

## Not built here

The spec's Deferred section lists what waits, and for what.
