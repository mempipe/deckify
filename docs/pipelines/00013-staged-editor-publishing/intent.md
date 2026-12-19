---
status: in-progress
---

# Staged editor publishing

## Problem

[Pipeline 00012](../00012-published-editor-package/intent.md) published `@mempipe/deckify-editor` to npm. Its [D3](../00012-published-editor-package/spec.md) has the workflow publish each version directly. npm trusts any run of that workflow in the `npm` environment, so a run alone puts a version on npm.

npm can stage a version instead. A staged version stays hidden until a maintainer approves it on npmjs.com or in the CLI, and approving always asks for two-factor authentication. npm recommends that a trusted publisher be allowed only to stage.

On 2026-12-20, while setting up the package's trusted publisher, the operator chose staging. The trusted publisher allows only `npm stage publish`. A workflow that runs `npm publish` now fails.

## Proposed outcome

The outcome is true when:

- **Every version is staged, then approved.** The workflow stages the version in `package.json`. It reaches npm only when a maintainer approves it with two-factor authentication.
- **The release steps say so.** The package's README names both steps: start the workflow, then approve the staged version.
- **Every check that passed before still passes** through `moon check --all`.

## Affected users and systems

- The operator, who approves each version.
- The publishing workflow and `packages/editor/publish.sh`.

## Constraints

- **The trusted publisher allows staging only.** The operator set it on npmjs.com.
- **The release guards in 00012 D3 stay.** Only the final npm command changes.
- **Do not change what the package holds.**

## Open questions

None.
