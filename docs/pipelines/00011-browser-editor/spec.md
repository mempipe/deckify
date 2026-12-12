# Browser editor: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-12, the request: the operator asked for an editor like docxify's, using what the engine supports today, filed as #21. The operator chose one pipeline for the bindings, the package and the demo, with editing together from the start.
- 2026-12-12, approval: the operator approved the intent.
- 2026-12-12, React: the intent asked, "Should the editor be a React component, as `@mempipe/docxify-editor` is, or framework-free modules that a host wraps?" The operator chose a React component, as docxify's is.
- 2026-12-12, publishing: the intent asked, "Should the package be published to npm in this pipeline, or only built?" The operator chose to build it only. Publishing is a later release step.
