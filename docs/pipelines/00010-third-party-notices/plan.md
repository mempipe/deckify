# Third-party notices: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Generate `NOTICES.md`** from Cargo's metadata and the embedded files' notices (D2, D3). Done.
2. **Print it with `deckify notices`** (D1). Done.
3. **Test that it is current, and that every embedded file has a notice.** Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate.

| Outcome | Verified by |
| --- | --- |
| A built binary can give every notice its licenses require | `tests/cli.rs`: `notices_prints_the_third_party_notices_the_binary_carries`. `tests/notices.rs`: `the_checked_in_notices_are_what_the_generator_writes`. `NOTICES.md` lists the 2 embedded files and 58 crates |
| A test fails if an embedded third-party file has no notice the binary gives | `tests/notices.rs`: `every_file_the_crates_embed_has_a_notice` |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-12 |

The staleness test was seen failing on an empty `NOTICES.md`. The embedded-file test was seen failing with `tableStyles.xml` taken out of the generator's list.
