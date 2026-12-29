import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { loadDeckEngine } from "./engine.ts";
import { formatting, look, whole, type TextFormat } from "./format.ts";
import { alone, type DeckSession } from "./session.ts";
import { plan, type Place } from "./text.ts";

const engine = await loadDeckEngine(readFileSync(new URL("./pkg/deckify_engine_wasm_bg.wasm", import.meta.url)));
const bytes = readFileSync(new URL("../../../fixtures/generated/basic.pptx", import.meta.url));

// Its paragraphs are "Bold plain", a line break and a field, "Second point" in red, and an empty one.
const shape = "slide:257/shape:2";
const p = (n: number, offset: number): Place => ({ paragraph: `${shape}/p:${n}`, offset });
const body = (session: DeckSession) => session.deck.slides.flatMap((s) => s.shapes).find((s) => s.id === shape)!.text!;

function set(session: DeckSession, start: Place, end: Place, format: TextFormat) {
  const applied = session.apply(formatting(body(session), start, end, format));
  assert.ok("made" in applied, JSON.stringify(applied));
}

/** Each paragraph's bold text. */
const bold = (session: DeckSession) =>
  body(session).paragraphs.map((paragraph) =>
    paragraph.inlines.filter((inline) => inline.formatting?.bold).map((inline) => inline.text).join(""),
  );

test("a selection has what all of it has, and leaves out what differs", () => {
  const text = body(alone(engine, bytes));
  assert.deepEqual(look(text, p(0, 0), p(0, 4)), {
    bold: true, italic: false, underline: false, size: 18, color: "000000", theme_color: undefined, link: false,
  });
  assert.equal(look(text, p(0, 0), p(0, 5))!.bold, undefined);
  assert.equal(look(text, p(0, 5), p(0, 0))!.bold, undefined, "whichever end comes first");
  assert.equal(look(text, p(0, 5), p(1, 3))!.color, undefined);
  assert.equal(look(text, p(1, 0), p(2, 0))!.color, "FF0000", "an empty line does not count");
});

test("a caret has what text typed there would have", () => {
  const text = body(alone(engine, bytes));
  const at = (n: number, offset: number) => look(text, p(n, offset), p(n, offset))!;
  assert.deepEqual([at(0, 0).bold, at(0, 4).bold, at(0, 5).bold], [true, true, false]);
  assert.equal(at(1, 12).color, "FF0000");
  assert.equal(at(2, 0).size, 18);
  assert.equal(at(0, 11).bold, false, "after a line break");
});

test("formatting a selection reaches every paragraph in it", () => {
  const session = alone(engine, bytes);
  set(session, p(1, 6), p(0, 5), { bold: true, color: { theme: "accent2" } });
  assert.deepEqual(bold(session), ["Boldplain2", "Second", ""]);
  assert.equal(look(body(session), p(0, 5), p(1, 6))!.theme_color, "accent2");
  assert.ok(session.undo());
  assert.deepEqual(bold(session), ["Bold", "", ""], "one step takes it all back");
});

test("formatting a whole shape reaches its empty lines", () => {
  const session = alone(engine, bytes);
  const { anchor, focus } = whole(body(session));
  set(session, anchor, focus, { size: 30 });
  assert.equal(look(body(session), anchor, focus)!.size, 30);
  assert.equal(look(body(session), p(2, 0), p(2, 0))!.size, 30);
});

test("typed text can be formatted as it is put in, over several lines", () => {
  const session = alone(engine, bytes);
  const planned = plan(body(session), p(1, 6), p(1, 6), { kind: "insert", text: "ly\nand", format: { bold: true } })!;
  const applied = session.apply(planned.commands);
  assert.ok("made" in applied);
  assert.deepEqual(body(session).paragraphs.map((paragraph) => paragraph.text).slice(1), ["Secondly", "and point", ""]);
  assert.deepEqual(bold(session).slice(1), ["ly", "and", ""]);
  assert.deepEqual(planned.caret(applied.made), p(2, 3));
});
