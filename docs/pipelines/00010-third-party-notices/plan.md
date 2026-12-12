# Third-party notices: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Generate `NOTICES.md`** from Cargo's metadata and the embedded files' notices (D2, D3). Done.
2. **Print it with `deckify notices`** (D1). Done.
3. **Test that it is current, and that every embedded file has a notice.** Done.
4. **Say in the notices that third-party work keeps its own terms,** as the operator asked. Done.
5. **Check every dependency's license with `cargo-deny`** (D4). Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate.

| Outcome | Verified by |
| --- | --- |
| A built binary can give every notice its licenses require | `tests/cli.rs`: `notices_prints_the_third_party_notices_the_binary_carries`. `tests/notices.rs`: `the_checked_in_notices_are_what_the_generator_writes`. `NOTICES.md` lists the 2 embedded files and 58 crates |
| A test fails if an embedded third-party file has no notice the binary gives | `tests/notices.rs`: `every_file_the_crates_embed_has_a_notice` |
| A dependency under a license outside the list fails the checks | `cargo deny check licenses`, run by `deckify-cli`'s `licenses` task |
| The checks run in one command | `moon check --all`: 10 tasks passed on 2026-12-12, the license check among them |

The staleness test was seen failing on an empty `NOTICES.md`. The embedded-file test was seen failing with `tableStyles.xml` taken out of the generator's list. The license check was seen failing with MIT taken out of the allowed list.
