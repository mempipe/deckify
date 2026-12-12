---
status: in-progress
---

# Third-party notices

## Problem

A built `deckify` binary holds third-party work whose licenses require their notices to go with every copy. Nothing carries those notices with a binary yet. Issue #16 tracks it.

The binary holds two kinds of third-party work:

- **Two files the engine embeds** through `include_str!`. Each has its notice beside it:
  - `crates/deckify-engine/presets/presetShapeDefinitions.xml`, the standard's preset shapes, under Ecma International's copyright license. Its notice is `presets/ECMA-COPYRIGHT.md`.
  - `crates/deckify-engine/tables/tableStyles.xml`, the default table style, under the MIT license. Its notice is `tables/MIT-LICENSE.md`.
- **73 Rust crates compiled into the command line,** counted with `cargo metadata` on 2026-12-12. All are under permissive licenses: 59 under MIT or Apache-2.0, 9 under MIT, and one each under Zlib, Unicode-3.0 with MIT or Apache-2.0, and other permissive choices. MIT, Zlib and Unicode-3.0 each require the copyright notice and license text with copies of the work, binaries included.

There is no release pipeline, so no binary has been distributed. Anyone who builds from source has the notices in the repository and in each crate's source.

## Proposed outcome

The outcome is true when:

- **A built binary can give every notice its licenses require,** for the work the open questions decide.
- **A test fails if an embedded third-party file has no notice the binary gives.**
- **The checks run in one command:** the tests, the formatting check and the lint.

## Affected users and systems

- Anyone who receives a `deckify` binary.
- The later release pipeline, which ships binaries.

## Constraints

- **The binary's behaviour otherwise does not change.**
- **The repository's own license, `LICENSE.md`, is unchanged.**

## Open questions

- Should this cover only the two embedded files #16 names, or also the 73 Rust crates compiled into the binary?
- Should it be built now, or with the release pipeline? No binary is distributed today, so nothing is out of compliance yet. Building it now settles how notices travel before a release depends on it.
