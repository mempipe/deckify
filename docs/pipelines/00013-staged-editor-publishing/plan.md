# Staged editor publishing: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Set the trusted publisher to allow staging only.** Done, by the operator, on npmjs.com. The package's settings list its one permission as `npm stage publish`, with the status pending validation.
2. **Have `publish.sh` run `npm stage publish`** (D1). Done.
3. **Name the approval step in the package's README.** Done.
4. **Stage the next version from the workflow, and approve it.** Done on 2026-12-19 UTC: `0.1.1`, from `main` at `dc7dae5`.

## What is verified, and by what

Verified on 2026-12-20, with npm 11.20.0.

| Outcome | Verified by |
| --- | --- |
| `npm stage publish --dry-run` reads `--dry-run` | Run on a copy of the built package with its version set to `0.1.1`: npm printed "Staging to https://registry.npmjs.org/ with tag latest and public access (dry-run)" and no stage id. `npm stage list @mempipe/deckify-editor` then found no staged version. Run in `packages/editor` at `0.1.0`, it stopped with "You cannot publish over the previously published versions: 0.1.0" |
| The workflow stages a version | Run 50513574114 of the Publish editor workflow, on `main` at `dc7dae5`: every step succeeded. `publish.sh` ran 7 tasks, then npm 11.20.0 staged `0.1.1`, 25 files, checksum `c91c9b67b7e04007a512fb88d96c982935790ab8`. `npm stage list` showed it staged by GitHub Actions, as trusted automation |
| A staged version carries provenance | The run's log: "Signed provenance statement with source and build information from GitHub Actions", published to the Sigstore transparency log. `npm view @mempipe/deckify-editor@0.1.1` lists a `https://slsa.dev/provenance/v1` attestation, and `npm audit signatures` verified it |
| Staging validates a new trusted publisher | After the run, the package's settings on npmjs.com showed the trusted publisher's status as Valid, where it had read pending validation |
| The staged version works before it is approved | `npm stage download` fetched the staged file, with the same checksum. Installed into an empty project outside the repository, the check in 00012 D4 passed, and no file named the build machine's home directory |
| It reaches npm only once approved | Before approval, `npm view` listed only `0.0.0-stage` and `0.1.0`. The operator approved it on npmjs.com with two-factor authentication. Then `latest` was `0.1.1`, its checksum the staged one, and `npm stage list` found nothing staged. npm records the version as published by GitHub Actions through the trusted publisher, with the operator as approver. The check in 00012 D4 passed again against `0.1.1` installed from npm, with npm 10.9.4 and Node 22.22.1: 21 packages |
| Every check that passed before still passes | `moon check --all`: 25 tasks passed. `bash -n packages/editor/publish.sh` passed |

## Not yet verified

Nothing in the intent's outcome.
