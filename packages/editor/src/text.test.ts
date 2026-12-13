import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { loadDeckEngine } from "./engine.ts";
import { alone } from "./session.ts";
import { plan, type Edit, type Place } from "./text.ts";

const engine = await loadDeckEngine(readFileSync(new URL("./pkg/deckify_engine_wasm_bg.wasm", import.meta.url)));
const bytes = readFileSync(new URL("../../../fixtures/generated/basic.pptx", import.meta.url));

/** Applies `edit` at the selection in a shape, and returns its paragraphs' text and where the caret went. */
function edited(shape: string, start: Place, end: Place, edit: Edit) {
  const session = alone(engine, bytes);
  const body = () => session.deck.slides.flatMap((s) => s.shapes).find((s) => s.id === shape)!.text!;
  const planned = plan(body(), start, end, edit);
  assert.ok(planned, "the edit changes something");
  const applied = session.apply(planned.commands);
  assert.ok("made" in applied, JSON.stringify(applied));
  return { text: body().paragraphs.map((p) => p.text), caret: planned.caret(applied.made) };
}

// slide:257/shape:3 holds "Box & more kept " and "Kept".
const box = "slide:257/shape:3";
const p = (n: number, offset: number): Place => ({ paragraph: `${box}/p:${n}`, offset });

test("typing replaces the selection and puts the caret after the text", () => {
  assert.deepEqual(edited(box, p(0, 0), p(0, 3), { kind: "insert", text: "Crate" }), {
    text: ["Crate & more kept ", "Kept"],
    caret: p(0, 5),
  });
});

test("Enter splits the paragraph, and the caret starts the new one", () => {
  assert.deepEqual(edited(box, p(0, 3), p(0, 3), { kind: "split" }), {
    text: ["Box", " & more kept ", "Kept"],
    caret: p(1, 0),
  });
});

test("Backspace at a paragraph's start joins it to the one before", () => {
  assert.deepEqual(edited(box, p(1, 0), p(1, 0), { kind: "backward" }), {
    text: ["Box & more kept Kept"],
    caret: p(0, 16),
  });
});

test("Delete at a paragraph's end joins the next one", () => {
  assert.deepEqual(edited(box, p(0, 16), p(0, 16), { kind: "forward" }), {
    text: ["Box & more kept Kept"],
    caret: p(0, 16),
  });
});

test("removing a selection across paragraphs joins them", () => {
  assert.deepEqual(edited(box, p(0, 4), p(1, 2), { kind: "backward" }), {
    text: ["Box pt"],
    caret: p(0, 4),
  });
});

test("pasted lines become paragraphs, and the caret ends the last", () => {
  assert.deepEqual(edited(box, p(0, 3), p(0, 3), { kind: "insert", text: "one\ntwo\nthree" }), {
    text: ["Boxone", "two", "three & more kept ", "Kept"],
    caret: p(2, 5),
  });
});

test("text outside the basic plane counts as one character each", () => {
  assert.deepEqual(edited(box, p(0, 0), p(0, 0), { kind: "insert", text: "🙂" }).caret, p(0, 1));
});
