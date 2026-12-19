# Staged editor publishing: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Set the trusted publisher to allow staging only.** Done, by the operator, on npmjs.com. The package's settings list its one permission as `npm stage publish`, with the status pending validation.
2. **Have `publish.sh` run `npm stage publish`** (D1). Done.
3. **Name the approval step in the package's README.** Done.
4. **Stage the next version from the workflow, and approve it.** To do, by the operator. It is the first run of the workflow.

## What is verified, and by what

Verified on 2026-12-20, with npm 11.20.0.

| Outcome | Verified by |
| --- | --- |
| `npm stage publish --dry-run` reads `--dry-run` | Run on a copy of the built package with its version set to `0.1.1`: npm printed "Staging to https://registry.npmjs.org/ with tag latest and public access (dry-run)" and no stage id. `npm stage list @mempipe/deckify-editor` then found no staged version. Run in `packages/editor` at `0.1.0`, it stopped with "You cannot publish over the previously published versions: 0.1.0" |
| Every check that passed before still passes | `moon check --all`: 25 tasks passed. `bash -n packages/editor/publish.sh` passed |

## Not yet verified

- **The workflow stages a version.** This waits for step 4.
- **Provenance on a staged version, and whether staging validates the new trusted publisher.** See D1.
