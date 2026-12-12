# deckify

deckify is a PPTX engine. It opens a deck into a document model that people and agents can read, edits it through commands that apply whole or are refused, and writes a PPTX that keeps everything it did not change. Several people and agents edit one deck through replicas that keep the editing state in [Yrs](https://github.com/y-crdt/y-crdt) and converge on the same deck.

It follows the approach of [docxify](https://github.com/mempipe/docxify), Mempipe's DOCX engine.

## Status

The first pipeline, [00001](docs/pipelines/00001-deck-engine/intent.md), is being built. Its [spec](docs/pipelines/00001-deck-engine/spec.md) records the decisions, and its [plan](docs/pipelines/00001-deck-engine/plan.md) says what is verified.

- `crates/deckify-engine` opens a PPTX, reads the deck, prepares commands and exports.
- `crates/deckify-engine-yrs` is the replica: the shared editing state in Yrs, with sync and undo.
- `crates/deckify-cli` is the command line.

Nothing is published to a registry.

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

## Developing

[proto](https://moonrepo.dev/proto) installs the tools, and [moon](https://moonrepo.dev/moon) runs the checks:

```bash
proto use
cargo install --locked cargo-deny@0.22.3
moon check --all
```

That runs the formatting check, the lint and the tests in every crate, and checks every dependency's license against `deny.toml`.

One check needs macOS with PowerPoint installed, and is run by hand. It opens edited copies of every fixture in PowerPoint and compares what PowerPoint reads with what the engine reads:

```bash
cargo build --release -p deckify-cli
python3 scripts/powerpoint_check.py
```

## How work is organised

Work is organised into pipelines under [`docs/pipelines/`](docs/pipelines/README.md). Each one holds an intent, a spec and a plan. [`AGENTS.md`](AGENTS.md) holds the instructions for coding agents.

## License

deckify is offered under the [Mempipe Source License](LICENSE.md), which makes the source available but is not an open source license. Commercial licenses are available from Mempipe. [CONTRIBUTING.md](CONTRIBUTING.md) says how to contribute.
