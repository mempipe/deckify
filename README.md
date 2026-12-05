# deckify

deckify is a PPTX engine. It opens a deck into a document model that people and agents can read, edits it through commands that apply whole or are refused, and writes a PPTX that keeps everything it did not change. Several people and agents edit one deck through replicas that keep the editing state in [Yrs](https://github.com/y-crdt/y-crdt) and converge on the same deck.

It follows the approach of [docxify](https://github.com/mempipe/docxify), Mempipe's DOCX engine.

## Status

There is no code yet. The first pipeline, [00001](docs/pipelines/00001-deck-engine/intent.md), states what the engine and its replica must do. Its intent awaits approval.

## How work is organised

Work is organised into pipelines under [`docs/pipelines/`](docs/pipelines/README.md). Each one holds an intent, a spec and a plan. [`AGENTS.md`](AGENTS.md) holds the instructions for coding agents.

## License

deckify is offered under the [Mempipe Source License](LICENSE.md), which makes the source available but is not an open source license. Commercial licenses are available from Mempipe. [CONTRIBUTING.md](CONTRIBUTING.md) says how to contribute.
