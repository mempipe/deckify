import assert from "node:assert/strict";
import { test } from "node:test";
import { nameFonts } from "./fonts.ts";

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
