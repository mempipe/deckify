# deckify

deckify is a PPTX engine. It opens a deck into a document model that people and agents can read, edits it through commands that apply whole or are refused, and writes a PPTX that keeps everything it did not change. Several people and agents edit one deck through replicas that keep the editing state in [Yrs](https://github.com/y-crdt/y-crdt) and converge on the same deck.

It follows the approach of [docxify](https://github.com/mempipe/docxify), Mempipe's DOCX engine.

## File format

[ECMA-376](https://ecma-international.org/publications-and-standards/standards/ecma-376/) is the primary specification for how deckify reads and writes Office Open XML presentations (PresentationML). The engine supports a subset of the format. The [format decision](docs/pipelines/00011-browser-editor/spec.md#d8--ecma-376-is-the-primary-specification) explains how we handle differences between the standard and applications.

## Status

Work is organised into [pipelines](docs/pipelines/README.md). Each one's spec records its decisions, and its plan says what is verified.

- `crates/deckify-engine` opens a PPTX, reads the deck, draws its slides, prepares commands and exports.
- `crates/deckify-engine-yrs` is the replica: the shared editing state in Yrs, with sync and undo.
- `crates/deckify-engine-wasm` exposes the replica to JavaScript, as WebAssembly.
- `crates/deckify-cli` is the command line.
- `packages/editor` is the browser editor, as the package `@mempipe/deckify-editor`.
- `apps/demo` is a page that uses the editor, with a collaboration server.

The editor package is published to npm. The crates are not published to a registry.

## Using it

The command line reads and writes JSON:

```bash
cargo run -p deckify-cli -- inspect deck.pptx
cargo run -p deckify-cli -- apply deck.pptx commands.json --out edited.pptx
cargo run -p deckify-cli -- validate edited.pptx
cargo run -p deckify-cli -- schema
cargo run -p deckify-cli -- notices
```

`inspect` names every node and says whether it can be edited. `commands.json` is an array of commands that name nodes by those IDs:

```json
[
  {"type": "insert_text", "at": {"paragraph": "slide:256/shape:1/p:0", "offset": 0}, "text": "Draft: "},
  {"type": "move_shape", "shape": "slide:256/shape:2", "x": 914400, "y": 1828800},
  {"type": "add_slide", "layout": "layout:2", "after": "slide:256"}
]
```

A batch applies whole or is refused. A refusal says which command was refused and why, and writes nothing. `schema` prints the JSON Schema of the commands, the inspection and the results. `notices` prints the notices of the third-party work the binary carries.

## The editor

`packages/editor` is the browser editor, `@mempipe/deckify-editor`. It shows a deck's slides as the engine draws them, and lets people edit them, alone or together, using what the engine supports. The [package's README](packages/editor/README.md) lists its modules and what a host provides.

## The demo

`apps/demo` is a page that uses the editor package, with a collaboration server. Build it, then start its server:

```bash
moon run demo:build
cd apps/demo && node web/collab-server.ts
```

Open `http://127.0.0.1:8767/`. The [demo's README](apps/demo/README.md) says what the editor does and how to check it.

## Developing

[proto](https://moonrepo.dev/proto) installs the tools, and [moon](https://moonrepo.dev/moon) runs the checks:

```bash
proto use
cargo install --locked cargo-deny@0.22.3
moon check --all
```

That runs the formatting check, the lint and the tests in every crate, checks that each builds for WebAssembly, and checks every dependency's license against `deny.toml`. It also builds the editor package and the demo, and runs their checks that need no browser. The check that drives the demo in headless Chrome needs Google Chrome, and is run by hand with `moon run demo:browser`.

The optional interoperability check requires macOS. It opens edited copies of the fixtures in Microsoft PowerPoint and compares the results with the engine. It measures compatibility with the installed version. It cannot establish ECMA-376 conformance. Run it only with a licensed installation whose [terms](https://www.microsoft.com/en-us/useterms) permit this use. Save your work and close the application first because the script can restart it.

```bash
cargo build --release -p deckify-cli
python3 scripts/powerpoint_check.py
```

## How work is organised

Work is organised into pipelines under [`docs/pipelines/`](docs/pipelines/README.md). Each one holds an intent, a spec and a plan. [`AGENTS.md`](AGENTS.md) holds the instructions for coding agents.

## License

deckify is offered under the [Mempipe Source License](LICENSE.md), which makes the source available but is not an open source license. Commercial licenses are available from Mempipe. [CONTRIBUTING.md](CONTRIBUTING.md) says how to contribute.

Third-party material keeps its own terms. The CLI and browser engine embed the [third-party notices](crates/deckify-cli/NOTICES.md). The demo links to licenses for its bundle and [sample decks](fixtures/real-world/README.md).
