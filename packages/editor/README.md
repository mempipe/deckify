# @mempipe/deckify-editor

The browser editor for PPTX, as a package. It wraps the deck engine's WebAssembly module, shows a deck's slides as the engine draws them, and lets people edit them, alone or together.

It is published to npm:

```bash
npm install @mempipe/deckify-editor
```

The published package holds the built modules, their types, the stylesheet and the WebAssembly module, so a host needs no Rust toolchain. The [demo's README](../../apps/demo/README.md) says what the editor does.

## The React component

`DeckEditor` is the editor with its interface: a toolbar, the slide list, the slide being edited, a toast for what the engine refuses, and a status bar.

```tsx
import { loadDeckEngine } from "@mempipe/deckify-editor/engine";
import { DeckEditor } from "@mempipe/deckify-editor/react";
import { alone } from "@mempipe/deckify-editor/session";
import "@mempipe/deckify-editor/styles.css";

const engine = await loadDeckEngine();
const session = alone(engine, bytes);

<DeckEditor session={session} fileName="deck.pptx" />;
```

- The host makes the session with `alone` or `connect`, and frees its replica (`session.replica.free()`) when done.
- `styles.css` is the one stylesheet to load.
- The component fills its parent, so the parent needs a height.

| Prop | What it does |
| --- | --- |
| `session` | The deck, from `alone` or `connect` |
| `mode` | `"edit"`, the default, or `"view"`, in which nothing changes the deck |
| `fileName` | The name the downloaded PPTX takes |
| `presence` | Who else is in a shared deck, from `connect`'s `presence` |
| `fonts` | Files that stand in for fonts the deck names. See [Fonts](#fonts) |
| `onNotice` | Called with everything the editor says in a toast, such as why the engine refused an edit |

A session the server made read-only has `canEdit` false, and stays view-only whatever `mode` says.

### Fonts

A deck names its fonts but does not usually carry them. Where the browser lacks one, text is drawn in a fallback of another width, and lines break at other places. A host can give a file for each font it expects:

```tsx
<DeckEditor
  session={session}
  fonts={[
    { family: "Calibri", url: "/fonts/carlito-400.woff2" },
    { family: "Calibri", url: "/fonts/carlito-700.woff2", weight: 700 },
    { family: "Calibri", url: "/fonts/carlito-400-italic.woff2", style: "italic" },
    { family: "Calibri", url: "/fonts/carlito-700-italic.woff2", weight: 700, style: "italic" },
  ]}
/>
```

- **`family` is the name the deck uses.** The font in the file may have another name. Carlito is an open font with Calibri's widths.
- **The system's font comes first.** A file is fetched only when text needs it, so one list can serve every deck. Where the browser has the font, a file is still fetched for characters that font lacks, unless `unicodeRange` leaves them out.
- **`url` is an address the page can load.** A file on another site needs that site to allow cross-origin requests. For a file the page already holds, use a `blob:` or `data:` address. Browsers do not let a page read a `file://` address.
- **`weight`, `style` and `unicodeRange`** are the CSS `@font-face` descriptors. Give `unicodeRange` when a font comes as one file for each script, as Fontsource publishes them.
- **Nothing else changes.** The rest of the page keeps its fonts, and a downloaded deck names the fonts it named before.

The package ships no fonts. Serve them under their own licenses.

### Styling

The controls are [Base UI](https://base-ui.com)'s, which have no look of their own. `styles.css` gives them a layout and a plain look, which a host changes from outside:

- **Custom properties.** Colours, fonts, the radius and the shadows are `--deckify-*` properties, listed at the top of `styles.css`. Set them on `:root`, because popups are drawn outside the editor's element.
- **Class names.** Each part has a class, such as `deckify-toolbar`, `deckify-slides`, `deckify-stage`, `deckify-selection` and `deckify-toast`.
- **Names.** Each toolbar control carries a `data-deckify` name, such as `add-slide`, `undo`, `bold` or `download`.

## Modules

Without the component, a host builds its own interface on the modules:

| Module | What it holds |
| --- | --- |
| `engine` | `loadDeckEngine`, a typed wrapper over the WebAssembly module |
| `session` | `alone` and `connect`, and `DeckSession`, which applies commands, undoes and redoes, and reads the deck and its drawings |
| `fonts` | `deckFonts`, which takes a host's list. Pass each of the session's drawings through its `draw` before showing it. Its `add` puts the fonts on the page, and returns a function that takes them off |
| `text` | How a caret in the drawing maps to a paragraph and an offset, and how an edit at a selection becomes engine commands |
| `format` | How the text at a selection looks, and the engine commands that change it |
| `types`, `wire.generated` | The engine's commands and inspection. `wire.generated` is generated from `deckify schema` |
| `collab-deps` | Yjs and the Hocuspocus provider, for a host that does not list them |
| `react` | `DeckEditor` |

## What a host provides

- **The WebAssembly module.** `loadDeckEngine()` fetches `deckify_engine_wasm_bg.wasm` beside the package's modules. A bundler may move it; pass its URL then. In Node, pass its bytes.
- **Licenses.** Keep the module's embedded notices intact. `NOTICES.md` in the package holds the same text that `engine.notices()` returns. Make it available to users alongside `LICENSE.md` and the license texts of the JavaScript dependencies you bundle. The [demo build](../../apps/demo/web/build.mjs) shows how.
- **Fonts,** if decks use ones a browser may lack. See [Fonts](#fonts).
- **Yjs and y-protocols,** as peer dependencies, so the host, the editor and the provider share one copy.
- **A collaboration server,** for `connect`. The demo's `web/collab-server.ts` is one.

## Publishing

Raise the version in `package.json` on `main` first. Below `1.0.0`, a change that breaks a host raises the second number, and anything else raises the third. A published version is never published again.

Then publish in two steps:

1. **Run the Publish editor workflow** from the repository's Actions tab, on `main`. It builds, runs the package's checks, and stages the version on npm. npm trusts the workflow, so there is no token. The workflow stops if the version is already on npm.
2. **Approve the staged version** from the package's Staged Packages tab on npmjs.com, or with `npm stage approve <stage-id>`. Either asks for two-factor authentication. The version is public only once it is approved. npm enables the approve button when its malware scan of the upload finishes.

The first version is published by hand, because npm sets up a trusted publisher only for a package that exists. The workflow runs `publish.sh`, and anyone with publish rights can run it the same way after `npm login`, from `main` as pushed. A version staged by hand is approved the same way. `packages/editor/publish.sh --dry-run` lists what would ship, from any commit.

npm trusts the workflow only from `main`. Two settings make that so:

1. **In the repository's settings, under Environments,** an environment named `npm`. Under its deployment branches and tags, choose selected branches and add a rule for `main`. Set it up before the workflow first runs: a run that names a missing environment creates one that admits every branch.
2. **On npmjs.com, in the package's trusted publisher,** the organization `mempipe`, the repository `deckify`, the workflow `publish-editor.yml` and the environment `npm`. npm does not check these names, and they are case-sensitive. Leave `npm publish` unticked, so the publisher can only stage. A new publisher expires unless a publish uses it within about two days.

[Pipeline 00012](../../docs/pipelines/00012-published-editor-package/spec.md) records what ships and why. [Pipeline 00013](../../docs/pipelines/00013-staged-editor-publishing/spec.md) records why each version is staged.

## Building and checking

From the repository's root:

```bash
moon run editor:build editor:test editor:types
```

`build` compiles the WebAssembly module, generates its glue with `wasm-bindgen-cli` at the version in `Cargo.lock`, and compiles the modules, which checks their types. `test` runs the modules' tests against the real WebAssembly module in Node. `types` fails when `src/wire.generated.ts` is not what `deckify schema` generates; `node src/generate-types.mjs` regenerates it.
