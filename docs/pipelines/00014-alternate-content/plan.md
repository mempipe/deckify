# Alternate content: plan

The goal is the outcome in the [intent](intent.md). The decisions are in the [spec](spec.md).

## Steps

1. **Select a branch of an `mc:AlternateContent`** in `import.rs` (D1), and read the selected shapes into the source shape.
2. **Carry the selected shapes into the deck** in `read.rs`, in a field that is not serialized (D2).
3. **Draw the selected shapes** in `render.rs` where the `mc:AlternateContent` stands (D2).
4. **Draw an embedded object as its picture** (D3).
5. **Check the three real-world decks against PowerPoint** with `scripts/render_compare.py`, as a benchmark.

## What is verified, and by what

Not yet run.
