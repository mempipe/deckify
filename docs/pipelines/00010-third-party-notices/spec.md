# Third-party notices: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-12, approval: the operator approved the intent.
- 2026-12-12, scope: the intent asked, "Should this cover only the two embedded files #16 names, or also the 73 Rust crates compiled into the binary?" The operator ruled that it covers both.
- 2026-12-12, timing: the intent asked, "Should it be built now, or with the release pipeline? No binary is distributed today, so nothing is out of compliance yet. Building it now settles how notices travel before a release depends on it." The operator ruled that it is built now.

## Notices

### D1 — The binary prints its notices with `deckify notices`

Proposed: awaiting operator approval.

`crates/deckify-cli/NOTICES.md` holds every notice. The binary embeds it with `include_str!`, and `deckify notices` prints it as Markdown. Every other command prints JSON; the notices are prose meant to be read.

**Why a command.** The notices then travel inside every copy of the binary, however it is distributed. A release archive could carry the file too, but there is no release pipeline yet. When there is one, it can copy the same file.

### D2 — The notices are generated from Cargo's metadata, and a test fails when they go stale

Proposed: awaiting operator approval.

`cargo run -p deckify-cli --example make_notices` writes `NOTICES.md`. The test `the_checked_in_notices_are_what_the_generator_writes` fails when the file differs from what the generator writes now, as the fixture decks are checked. Both share the generator in `crates/deckify-cli/tests/common/notices.rs`.

The generator lists:

- **The two embedded files,** each with the notice beside it. A second test, `every_file_the_crates_embed_has_a_notice`, finds each `include_str!` and `include_bytes!` in the crates' sources, and fails when one names a file the generator does not list.
- **Each third-party crate linked into the binary,** by name and version. That is every package `deckify-cli` depends on as a normal dependency, directly or through other packages, on any platform. A proc macro runs at compile time and is not linked, so neither it nor what only it depends on is listed.

**Why every platform.** The file is the same on every host, so the test does not depend on where it runs. It lists a few crates only one platform links, such as `r-efi` for UEFI.

**The count.** 58 crates are linked, not the intent's 73. The other 15 are proc macros and what only they depend on, such as `serde_derive` and `syn`.

### D3 — Where a crate offers a choice of licenses, its notice takes MIT

Proposed: awaiting operator approval.

A crate's notice carries its license files: those named for a license, `COPYING` or `NOTICE`. Where its license is a choice, every choice in the binary includes MIT or MIT-0, and the notice takes that one. It leaves out the Apache, Unlicense and CC0 texts. Files a choice does not cover stay, such as `unicode-ident`'s Unicode license, which its license requires with AND, and `parking`'s third-party file.

Two crates ship no license file. Their license texts are kept in `crates/deckify-cli/notices/`, copied from their repositories:

- `yrs.txt`, the `LICENSE` of y-crdt at commit `1496e1d05dda309d1ed0414b5e10a67655ce0105`;
- `r-efi.txt`, the `AUTHORS` of r-efi at tag `v6.0.0`, which holds its licenses and copyright holders.

The generator fails on a crate that ships no license file and has no kept text, so a new one cannot slip through.
