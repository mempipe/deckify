# Table inspected size: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Read every fixture table's frame back from PowerPoint,** and record it in D1. Done.
2. **Read a table's size from its grid** in `read.rs` (D1). Done.
3. **Leave a locked half of a frame as the file states it** in `export.rs` (D2). Done.
4. **Compare a table's size in `scripts/powerpoint_check.py`,** not only its offset, with its height as a lower bound. Done.

## What is verified, and by what

`moon check --all` runs `format`, `lint` and `test` in every crate. The PowerPoint check needs PowerPoint, so it is run by hand.

| Outcome | Verified by |
| --- | --- |
| The inspection reports a table's width as PowerPoint shows it | `tests/commands.rs`: `a_table_reads_as_wide_as_its_columns_and_at_least_as_tall_as_its_rows`. `python3 scripts/powerpoint_check.py` on the 9 decks with tables, on 2026-12-11: every width matches |
| The inspection reports a table's height as the open question decided | The same test. The PowerPoint check: every height matches exactly but 2, in `zenodo-5118798-google-slides.pptx`, listed in D1, which are short |
| The PowerPoint check compares each size the inspection reports | `scripts/powerpoint_check.py` compares a table's offset and width exactly, and its height as a lower bound, as the operator ruled. On 2026-12-11 it checked 53 copies of the 9 decks with tables: none failed. Compared exactly, the 6 copies of the Google Slides deck reported the 2 short heights |
| What the engine draws, and what an export writes, do not change | Every fixture rendered before and after the change: the SVGs are identical. The test above exports a moved table and finds its stated size kept |
| The checks run in one command | `moon check --all`: 9 tasks passed on 2026-12-11 |

The new test was seen failing before the reading changed, and again when the export wrote a locked half.
