# Published editor package: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Make the manifest ready to publish** (D1): version `0.1.0`, `publishConfig`, `NOTICES.md` in `files`, and no `private`. Done.
2. **Copy the notices beside the package in the build** (D2). Done.
3. **Add `packages/editor/publish.sh` and `.github/workflows/publish-editor.yml`** (D3). Done.
4. **Name the WebAssembly target in `rust-toolchain.toml`** (D3). Done.
5. **Say in the READMEs how to install the package and how to publish it.** Done.
6. **Check a project outside the repository against the packed file** (D4). Done.
7. **Publish `0.1.0` by hand with `publish.sh`.** Done, by the operator, on 2026-12-19, from `main` at `aaa496d`.
8. **Set up the `npm` environment, admitting only `main`** (D3). To do, by the operator, before step 11.
9. **Name the trusted publisher on npmjs.com, with the environment** (D3). To do, by the operator, after step 7 and within two days before step 11.
10. **Check a project outside the repository against the version on npm** (D4). Done.
11. **Publish a version from the workflow.** To do, by the operator, with the next version. It is the first run of the workflow, and it validates the trusted publisher.

## What is verified, and by what

Verified on 2026-12-16, at commit `bd062f6`. The release guards were verified on 2026-12-19, at commits `7c08ad9` and `1b5e92d`. The published version was checked on 2026-12-19, at commit `aaa496d`.

| Outcome | Verified by |
| --- | --- |
| The package installs from npm | `npm view @mempipe/deckify-editor@0.1.0` gives checksum `cc0b1b839fdd225b92d2d5913d35b1e03d50f99e`, the one the dry run at `1b5e92d` gave. The package runs no install script, so installing it builds nothing |
| The package holds the built modules with their types, the stylesheet and the WebAssembly module | `npm pack` in `packages/editor`: 25 files, 649 kB packed, 2.9 MB installed. They are `dist/`, `LICENSE.md`, `NOTICES.md`, `README.md` and `package.json`. `dist/` holds `pkg/deckify_engine_wasm_bg.wasm`, `ui/styles.css`, and each module with its `.d.ts`. No source, test or fixture deck is inside |
| It states its license, and the license text ships inside it | The packed file holds `LICENSE.md`, and the manifest names it |
| Its third-party notices go with it | The outside project read `NOTICES.md` from the installed package, and it equalled what `engine.notices()` returned |
| Publishing is one step, and the repository stores no credential | `packages/editor/publish.sh --dry-run`: the checks passed, `0.1.0` was not on npm, and npm 11.20.0 would publish the 25 files above, with checksum `506e6a18fd7b15a9c185252518f98981ed3da7e8`. With an uncommitted file in the checkout, the script stopped before any check. At `7c08ad9`, off `main`: without `--dry-run` the script stopped before any check, and with it the dry run went ahead and would publish 25 files, with checksum `59eebb4f1b08526e2bc0ecb5f9a557d19c97aee5`. At `1b5e92d`, the script refused `--dry-run --no-dry-run` and a tarball's path before any check, the dry run would publish 25 files with checksum `cc0b1b839fdd225b92d2d5913d35b1e03d50f99e`, the package README having changed, and the module held no path under the home directory. At `aaa496d`, with `0.1.0` on npm, `--dry-run` stopped before any check, with exit 1 |
| It holds nothing private | At `7c08ad9`, before a dry run, a line was added to the built `dist/session.js` and a file to `src/pkg/`. The dry run rebuilt without moon's cache, the line was gone, and the stray file was not among the 25. `strings` finds no path under the home directory in the module, where the build before this fix held 72 under `~/.cargo`. Dependencies' paths now read `/cargo/registry/...` |
| A project outside this repository can use it | The packed file, installed with npm 10.9.4 into an empty project outside the repository, under Node 22.22.1: 21 packages. The check in D4 passed. The deck's 3 slides drew, the unedited export was the deck's bytes, and the view-only edit was refused with "This deck is view only". The same check passed against `0.1.0` installed from npm, with the same npm, Node and package count. It also imported the `react` entry, which exports `DeckEditor` |
| Every check that passed before still passes | `moon check --all`: 25 tasks passed. `moon run demo:browser`, by hand in headless Chrome: 25 checks passed |

## Not yet verified

- **The workflow.** It has not run yet. Its first run is step 11, with the next version. Its steps are docxify's, whose runs succeed, apart from the step that installs `cargo-deny`.
- **The package under a bundler other than the demo's esbuild.** See the spec's deferred list.
