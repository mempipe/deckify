import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as Y from "yjs";
import { loadDeckEngine } from "./engine.ts";
import { DeckSession, SEEDER, alone } from "./session.ts";

const engine = await loadDeckEngine(readFileSync(new URL("./pkg/deckify_engine_wasm_bg.wasm", import.meta.url)));

test("the browser binary carries the same notices as the CLI", () => {
  const notices = readFileSync(new URL("../../../crates/deckify-cli/NOTICES.md", import.meta.url), "utf8");
  assert.equal(engine.notices(), notices);
});

const fixture = (name: string) => readFileSync(new URL(`../../../fixtures/generated/${name}`, import.meta.url));
const paragraphs = (session: DeckSession, shape: string) =>
  session.deck.slides.flatMap((s) => s.shapes).find((s) => s.id === shape)?.text?.paragraphs.map((p) => p.text);

test("an edit changes the deck and its drawing, and undo takes it back", () => {
  const session = alone(engine, fixture("basic.pptx"));
  assert.equal(session.slides.length, 3);
  const applied = session.apply([
    { type: "insert_text", at: { paragraph: "slide:257/shape:1/p:0", offset: 0 }, text: "My " },
  ]);
  assert.deepEqual(applied, { made: [null] });
  assert.deepEqual(paragraphs(session, "slide:257/shape:1"), ["My Second slide"]);
  assert.match(session.slides[1], />My Second slide</);
  assert.ok(session.undo());
  assert.deepEqual(paragraphs(session, "slide:257/shape:1"), ["Second slide"]);
});

test("a refused edit says why and changes nothing", () => {
  const session = alone(engine, fixture("basic.pptx"));
  const version = session.version;
  const applied = session.apply([{ type: "resize_shape", shape: "slide:257/shape:9", width: 1, height: 1 }]);
  assert.ok("refused" in applied);
  assert.match(applied.message, /a table's size comes from its columns and rows/);
  assert.equal(session.version, version);
});

test("two people editing together end with the same deck", () => {
  const bytes = fixture("basic.pptx");
  // What the collaboration server seeds a room with.
  const seeder = engine.open(SEEDER, bytes);
  const seed = seeder.save();
  seeder.free();
  const docs = [new Y.Doc(), new Y.Doc()];
  for (const doc of docs) Y.applyUpdate(doc, seed);
  // The server relays each document's updates to the other.
  docs[0].on("update", (update: Uint8Array, origin: unknown) => origin !== "relay" && Y.applyUpdate(docs[1], update, "relay"));
  docs[1].on("update", (update: Uint8Array, origin: unknown) => origin !== "relay" && Y.applyUpdate(docs[0], update, "relay"));
  const [ada, bob] = docs.map((ydoc, i) => {
    const replica = engine.join(10 + i, bytes, Y.encodeStateAsUpdate(ydoc));
    return new DeckSession(replica, { ydoc, awareness: null });
  });

  ada.apply([{ type: "insert_text", at: { paragraph: "slide:257/shape:1/p:0", offset: 0 }, text: "Ada's " }]);
  bob.apply([{ type: "move_shape", shape: "slide:257/shape:3", x: 7, y: 8 }]);
  ada.resume();
  bob.resume();
  assert.deepEqual(paragraphs(bob, "slide:257/shape:1"), ["Ada's Second slide"]);
  const frame = (s: DeckSession) => s.deck.slides[1].shapes.find((shape) => shape.id === "slide:257/shape:3")?.frame;
  assert.deepEqual([frame(ada)?.x, frame(ada)?.y], [7, 8]);
  assert.deepEqual(ada.export(), bob.export());
});
