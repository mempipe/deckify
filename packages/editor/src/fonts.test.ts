import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { loadDeckEngine } from "./engine.ts";
import { deckFonts, nameFonts } from "./fonts.ts";
import { alone } from "./session.ts";

const names = new Map([
  ["calibri", "deckify-font-1"],
  ["bodoni & co", "deckify-font-2"],
]);
const styled = (face: string) => `<span style="font-size:18px;font-family:&quot;${face}&quot;,sans-serif;font-weight:bold">a</span>`;

test("an alternative is named after the font it stands for, and before the fallback", () => {
  assert.equal(
    nameFonts(styled("Calibri"), names),
    `<span style="font-size:18px;font-family:&quot;Calibri&quot;,deckify-font-1,sans-serif;font-weight:bold">a</span>`,
  );
});

test("a font is matched whatever its case, and whole", () => {
  assert.match(nameFonts(styled("CALIBRI"), names), /&quot;CALIBRI&quot;,deckify-font-1,/);
  assert.equal(nameFonts(styled("Calibri Light"), names), styled("Calibri Light"));
});

test("a font whose name XML escapes is matched", () => {
  assert.match(nameFonts(styled("Bodoni &amp; Co"), names), /Co&quot;,deckify-font-2,/);
});

test("text that reads like the drawing's own markup is not changed", () => {
  const text = `<span>style="font-family:&amp;quot;Calibri&amp;quot;,sans-serif" font-family:"Calibri",sans-serif</span>`;
  assert.equal(nameFonts(text, names), text);
});

test("every use of a font in the engine's own drawing is named", async () => {
  const engine = await loadDeckEngine(readFileSync(new URL("./pkg/deckify_engine_wasm_bg.wasm", import.meta.url)));
  const { slides } = alone(engine, readFileSync(new URL("../../../fixtures/generated/basic.pptx", import.meta.url)));
  // The outer tag names Carlito in a default for every deck.
  const drawing = slides.map((svg) => svg.slice(svg.indexOf(">"))).join("");
  const uses = drawing.split("Carlito").length - 1;
  assert.ok(uses > 0);
  const named = nameFonts(drawing, new Map([["carlito", "deckify-font-1"]]));
  assert.equal(named.split("deckify-font-1").length - 1, uses);
});

test("two copies of the package on one page never give a font the same name", async () => {
  const copy: string = "./fonts.ts?copy";
  const other: { deckFonts: typeof deckFonts } = await import(copy);
  const fonts = [{ family: "Calibri", url: "a.woff2" }];
  assert.notEqual(deckFonts(fonts).draw(styled("Calibri")), other.deckFonts(fonts).draw(styled("Calibri")));
});
