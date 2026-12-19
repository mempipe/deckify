# Staged editor publishing: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-20, the request: npm warned against letting the trusted publisher run `npm publish`. The operator chose staging, so the trusted publisher allows only `npm stage publish`, and asked for the workflow to match.

## Publishing

### D1 — `publish.sh` stages each version, and a maintainer approves it

Overturns: 00012 D3

00012 D3 ends with `publish.sh` running `npm publish`. It now runs `npm stage publish`. Everything before that stays as D3 records it: the `npm` environment, the stop for a commit that is not `main` as pushed, the stop for a version already on npm, the checks without moon's cache, and the check for home-directory paths.

- **Both paths stage.** The workflow and a run by hand use the same script, so the two paths do not drift. A version run by hand is approved the same way.
- **Approving publishes.** A maintainer approves the staged version from the package's Staged Packages tab on npmjs.com, or with `npm stage approve <stage-id>`. Either asks for two-factor authentication. The workflow cannot approve, because npm does not accept GitHub's identity token for it. npm keeps the approve button disabled until its malware scan of the upload finishes.
- **`--dry-run` still works.** In npm 11.20.0, `npm stage publish` is `npm publish` with staging turned on. It reads `--dry-run` and makes the same exchange with GitHub. `lib/commands/stage/publish.js` subclasses `lib/commands/publish.js`. npm 11.15.0 is the first to stage, and `.prototools` pins 11.20.0.
- **The stop for a version already on npm does not see a staged version.** npm hides a staged version until it is approved. Its documentation says a version that is already staged cannot be published, and does not say what staging it again does. This is tolerated: running the workflow twice for one version is a slip the operator sees in the Staged Packages tab, and rejects there.
- **The workflow's steps do not change.** npm names the action it allows in the trusted publisher, not in the workflow. Only the workflow's opening comment changes, to say it stages.

These are not known yet, and the first run of the workflow shows them:

- **Whether a staged version carries provenance.** npm attaches provenance to a version published by trusted publishing. Its documentation does not say whether a staged version gets it. Its code takes the same path for both.
- **Whether staging validates a new trusted publisher.** npm says a new publisher must make its first successful publish within 2 days, or it expires and cannot be edited. Its documentation does not say whether a staged publish counts. The publisher was added before a version was ready, and npm asks for that publish before 2026-12-21, 16:07 UTC. If it expires, it is removed and added again when the next version is ready, as 00012 D3 advises.
