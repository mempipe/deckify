---
status: in-progress
---

# Published editor package

## Problem

The browser editor is a package, `@mempipe/deckify-editor`, but only this repository can use it.

- **It is not published.** It is `private`, at version `0.0.0`, and npm holds no package of that name. Its built files are not in the repository.
- **Building it needs the engine's toolchain:** Rust, the WebAssembly target and `wasm-bindgen-cli`. A web application that only wants to show a deck should not need those in its own build.

[Pipeline 00011](../00011-browser-editor/spec.md) built the package and left publishing as a later release step.

Nothing outside this repository uses deckify yet. The first program that would is Mempipe's app. [Pipeline 00001](../00001-deck-engine/intent.md) records that a PPTX's original tab in Mempipe shows no preview. It names that tab, view-only, as the first place a deck is to be shown. The editor has a view mode for it.

docxify published its editor in its [pipeline 00016](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00016-published-editor-package/spec.md), and Mempipe's app was that package's first user. On 2026-12-16 the operator asked for an intent to release deckify's editor by the same technique.

## Proposed outcome

The outcome is true when:

- **The package installs from npm.** `@mempipe/deckify-editor` can be installed at a real version, by a program with no Rust toolchain.
- **It holds what a host needs to run it:** the built modules with their types, the stylesheet and the WebAssembly module.
- **It states its license, and the license text ships inside it.**
- **Its third-party notices go with it.** A program that installs the package can give every notice that the work inside it requires.
- **Publishing a new version is one documented step that the operator starts.** The repository stores no npm credential.
- **A project outside this repository can use it.** A project that installs the package from npm opens a deck through it and shows it. The spec says how that was checked.
- **Every check that passed before still passes** through `moon check --all`.

## Affected users and systems

- Programs that build on the editor, first Mempipe's app.
- The npm registry, where the package becomes public under the `@mempipe` organization.
- This repository, which gains its first GitHub workflow.
- The demo, which keeps using the package from the workspace.

## Constraints

- **Publish as docxify does.** Its [00016 D1 and D2](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00016-published-editor-package/spec.md) record the technique:
  - The package is public on npm, with its built files and the WebAssembly module inside.
  - A workflow publishes the version in `package.json`. The operator starts it by hand, and it runs only from `main`.
  - npm trusts that workflow through GitHub's identity, with no token.
  - One script does the publishing. It stops when the checkout has uncommitted changes or the version is already on npm, and it runs the package's checks before it publishes.
  - The first version is published by hand with the same script, because npm sets up a trusted publisher only for a package that exists.

  A departure from this is a decision in the spec that says why.
- **Publishing is the operator's act.** The builder prepares the package, the script and the workflow. The operator holds the npm account, publishes the first version, and names the trusted publisher on npmjs.com.
- **The package is public once published.** It must hold nothing private: no credentials and no internal addresses. It must hold no fixture deck, because the content inside the third-party decks has not been cleared for republication.
- **A published version is never replaced.** A fix is a new version.
- **The package's license is this repository's source-available license.** A dependency must stay compatible with it.
- **Do not change what the editor does or how the demo behaves.**
- **Mempipe's use of the package is Mempipe's change,** not this pipeline's.
- **No font loading is added.** docxify's 00016 also let a host name where its fonts are served. This editor loads no fonts. Issue #13 tracks fonts.
- **No workflow runs the checks on a pull request.** [00001](../00001-deck-engine/spec.md) leaves that until the operator asks for it. The publishing workflow is the only one this pipeline adds.

## Open questions

None about the requested outcome. The first version number, what ships inside the package and how its notices travel with it are implementation decisions.
