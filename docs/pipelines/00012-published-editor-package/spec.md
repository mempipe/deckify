# Published editor package: decisions

## Set by the operator

These are not the builder's to change.

- 2026-12-16, the request: the operator asked for an intent to release the editor by the technique docxify uses for its own.
- 2026-12-16, approval: the operator approved the intent and asked for the work to start.
- 2026-12-18, decisions: the operator approved D1 and D2.
- 2026-12-18, review: npm trusted any branch's copy of the workflow, because D3 named no environment. The operator ruled that publishing be tied to `main` by a GitHub environment that npm's trusted publisher names, and said the operator would set it up. D3 records it.
- 2026-12-18, review: the workflow names its actions by tag, which upstream can move. The operator kept the tags, as docxify's workflow does.

## The package

### D1 — The package publishes to npm with its built files inside

This follows [docxify 00016 D1](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00016-published-editor-package/spec.md).

- **Name and access.** `@mempipe/deckify-editor`, public. `publishConfig.access` says so, because a scoped package is private by default.
- **Version.** `0.1.0`, the first published version. While the version is below `1.0.0`, a change that breaks a host raises the second number, and anything else raises the third. A published version is never published again.
- **What ships.** `dist/`, `LICENSE.md` and `NOTICES.md`, named in `files`. npm adds `README.md` and `package.json` itself. The sources, the tests, `src/pkg/` and `publish.sh` stay out. No fixture deck is in `dist/`.
- **The WebAssembly module ships inside,** at `dist/pkg/deckify_engine_wasm_bg.wasm`. A host needs the file to run the engine at all, and building it needs Rust, the WebAssembly target and `wasm-bindgen-cli`. It is 2,624 KiB, or 596 KiB compressed with gzip.
- **License.** `"license": "SEE LICENSE IN LICENSE.md"`, which is npm's form for a license that has no SPDX name. The build copies the repository's `LICENSE.md` beside the package, so the text ships with it. The copy is not committed.
- **The demo is unchanged.** It still depends on the package as `workspace:*`.

Measured on the packed file: 25 files, 649 kB packed and 2.9 MB installed. A project that installs it with npm gets 21 packages in all, 94 MB. The icons are 52 MB of that and Base UI 21 MB.

### D2 — The notices ship as a file, beside the copy the module embeds

The build copies `crates/deckify-cli/NOTICES.md` beside the package as `NOTICES.md`, as it copies `LICENSE.md`. The copy is not committed.

- **It is the text `engine.notices()` returns.** [00011 D9](../00011-browser-editor/spec.md) put the notices inside the module, so they stay with it when a host moves it. The file lets someone who holds only the installed package read them without running the module.
- **It stays current by the existing test.** `the_checked_in_notices_are_what_the_generator_writes` fails when the generated file is stale, and `publish.sh` runs it before publishing (D3).
- **The package's npm dependencies are not inside it.** The TypeScript compiler writes each module without bundling. A host installs the dependencies from npm, each with its own license files. A host that bundles them carries their notices, as 00011 D9 says.

### D3 — A workflow publishes, and npm trusts it without a token

Proposed: awaiting operator approval.

This follows [docxify 00016 D2](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00016-published-editor-package/spec.md). `.github/workflows/publish-editor.yml` publishes the version in `package.json`. The operator starts it by hand from the repository's Actions tab.

- **No token.** npm trusts the workflow through GitHub's OIDC identity. The repository stores no npm secret.
- **Provenance.** npm attaches a signed statement of the commit and workflow that built each version. It does this by itself for a public package published from a public repository.
- **Only from `main`.** The job runs in the repository's `npm` environment, which admits only `main`, and npm's trusted publisher names that environment. npm then refuses a run from any other branch. A check in the workflow file would not do this, because a branch can carry its own copy of the file without the check.
- **What it runs.** It installs the tools in `.prototools` and the Rust toolchain, installs `cargo-deny`, then runs `packages/editor/publish.sh`. The script stops if the checkout has uncommitted changes, if its commit is not `main` as pushed to GitHub, or if the version is already on npm. Its one option is `--dry-run`, which goes ahead from any commit, so what would ship can be seen before merging. It passes nothing else to npm, because npm would read a later `--no-dry-run`, or a tarball's path, in a way the script's checks do not. It runs `moon run --force editor:test editor:types deckify-cli:test deckify-cli:licenses`, which builds first, without taking outputs from moon's cache. So what is published passed the package's checks, its notices are current, and its Rust dependencies' licenses are on the allowed list. Then it runs `npm publish`.
- **npm, not pnpm, publishes.** npm 11.5.1 or later makes the OIDC exchange. `.prototools` already pinned npm 11.20.0, and `publish.sh` prints the npm version before it publishes.
- **No toolchain cache.** A run that restored a cache written by another branch's run would publish what that cache holds. The cost is installing every tool, and building `wasm-bindgen-cli` and `cargo-deny`, on each run.
- **Nothing in the package names the machine that built it.** rustc writes each dependency's absolute source path into the WebAssembly module, under Cargo's home directory, which is in the user's home. The build maps that directory to `/cargo`. `publish.sh` stops if any built file still holds the home directory's path. The build also clears `src/pkg/` before writing it, because `dist/pkg/` is a copy of it and a file left there would ship.
- **The first version is published by hand.** npm sets up a trusted publisher only for a package that already exists. The operator signs in with `npm login` and runs `publish.sh`. The same script serves both, so the two paths do not drift.

These differ from docxify's repository:

- **The release guards above.** The `npm` environment, the stop for a commit that is not `main` as pushed, the single `--dry-run` option, the build without moon's cache, clearing `src/pkg/`, and the path remapping with its check. docxify's workflow and script have none of them. The bullets above give each one's reason.
- **`rust-toolchain.toml` now names the `wasm32-unknown-unknown` target.** It named none. A machine that had added the target by hand built the package, and a fresh runner would not have.
- **The workflow installs `cargo-deny` in a step of its own.** docxify installs it through a moon task that its license check depends on. Here [00010 D4](../00010-third-party-notices/spec.md) records that it is installed with `cargo install`, as the README says. The workflow runs the README's command, so that decision stands. The version is then written in the README and in the workflow.

The `npm` environment is set up in the repository's settings before the workflow first runs, with a deployment branch rule for `main` alone. A job that names an environment that does not exist creates it with no rule, which would admit any branch.

On npmjs.com, the package's trusted publisher names the organization `mempipe`, the repository `deckify`, the workflow `publish-editor.yml` and the environment `npm`. docxify's [00016 plan](https://github.com/mempipe/docxify/blob/main/docs/pipelines/00016-published-editor-package/plan.md) records what went wrong there, and it applies here:

- npm does not check these names when they are saved, and they are case-sensitive.
- The publisher must allow `npm publish`. npm leaves that off unless it is ticked.
- A newly added publisher must publish within about two days, or it expires. So it is added when a version is ready for the workflow to publish.
- A run without a working publisher fails with `ENEEDAUTH`, as if no one had logged in. When that happens, check the publisher's status on npmjs.com.
- npm reviews a new package's first version, and for a few minutes the package holds only a placeholder version.

### D4 — A project outside the repository is checked in Node, from the packed file and then from npm

Proposed: awaiting operator approval.

The intent's outcome leaves it to the spec to say how an outside project was checked.

An empty project outside this repository installs the package with npm. A Node program there:

- imports `engine`, `session` and `react` by the package's name;
- loads the WebAssembly module from the installed package;
- opens `fixtures/real-world/python-pptx.pptx`, reads the deck and draws its slides;
- checks that an unedited export is the deck's own bytes;
- opens the deck view-only and has an edit refused;
- compares the package's `NOTICES.md` with what `engine.notices()` returns.

Before the first version is published, the project installs the file `npm pack` writes. That file is what `npm publish` uploads. After the operator publishes, the same check runs against the version on npm. The [plan](plan.md) records each run.

## Deferred

This waits for the condition named.

- **The package in a page built by another bundler.** The demo's browser check covers the component as esbuild bundles it from the workspace. A page that installs the published package is checked in the first host that does, Mempipe's app.
