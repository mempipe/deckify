// Editing together end to end, in Node: collab-server.ts on a spare port, and
// sessions connected through Hocuspocus as the page connects them. Exits
// non-zero on any failure.
//
//   node web/collab-check.ts
//
// Checks that a shared deck becomes a room, that two people's edits reach
// each other and leave them with the same deck, that undo takes back only
// one's own change, and that the server drops what someone without the key
// sends.

import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import { isDeepStrictEqual } from "node:util";
import { loadDeckEngine } from "@mempipe/deckify-editor/engine";
import { Y } from "@mempipe/deckify-editor/collab-deps";
import { connect, type DeckSession } from "@mempipe/deckify-editor/session";

const root = fileURLToPath(new URL("..", import.meta.url));
const engine = await loadDeckEngine(readFileSync(fileURLToPath(import.meta.resolve("@mempipe/deckify-editor/deckify_engine_wasm_bg.wasm"))));
const PORT = 18769;
let failures = 0;
const check = (ok: boolean, what: string) => {
  console.log(`${ok ? "ok" : "FAIL"} ${what}`);
  if (!ok) failures += 1;
};

const server = spawn(process.execPath, [join(root, "web/collab-server.ts"), "--port", String(PORT)], { stdio: ["ignore", "pipe", "inherit"] });
process.on("exit", () => server.kill());
await new Promise<void>((resolve, reject) => {
  server.stdout!.on("data", (chunk: Buffer) => chunk.toString().includes("Collaboration demo") && resolve());
  server.on("exit", (code) => reject(new Error(`server exited with ${code}`)));
});

const bytes = new Uint8Array(readFileSync(join(root, "fixtures/generated/basic.pptx")));
const shared = await fetch(`http://127.0.0.1:${PORT}/share?name=basic.pptx`, { method: "POST", body: bytes });
const { room, key } = (await shared.json()) as { room: string; key: string };
check(shared.ok && /^[0-9a-f]{32}$/.test(room), "sharing a deck makes a room");
const base = new Uint8Array(await (await fetch(`http://127.0.0.1:${PORT}/room/${room}.pptx`)).arrayBuffer());
check(isDeepStrictEqual(base, bytes), "the room serves the deck it was shared with");

const enter = async (name: string, withKey: boolean) =>
  (await connect(engine, { url: `ws://127.0.0.1:${PORT}/collab`, room, key: withKey ? key : undefined, base, user: { name }, presence: () => {} }));
const ada = await enter("Ada", true);
const bob = await enter("Bob", true);
const viewer = await enter("Vic", false);
check(ada.session.canEdit && !viewer.session.canEdit, "the key lets someone edit, and its absence makes them a viewer");

/** Waits until every session's deck satisfies `ok`, applying what has arrived. */
async function settle(sessions: DeckSession[], ok: (s: DeckSession) => boolean) {
  const deadline = Date.now() + 10000;
  while (Date.now() < deadline) {
    for (const s of sessions) s.resume();
    if (sessions.every(ok)) return true;
    await delay(50);
  }
  return false;
}
const title = (s: DeckSession) => s.deck.slides[1].shapes.find((shape) => shape.id === "slide:257/shape:1")?.text?.paragraphs[0].text;
const count = (s: DeckSession) => s.deck.slides.length;

ada.session.apply([{ type: "insert_text", at: { paragraph: "slide:257/shape:1/p:0", offset: 0 }, text: "Ada " }]);
bob.session.apply([{ type: "delete_slide", slide: "slide:258" }]);
const all = [ada.session, bob.session, viewer.session];
check(await settle(all, (s) => title(s) === "Ada Second slide" && count(s) === 2), "two people's edits reach everyone");
check(isDeepStrictEqual(ada.session.export(), bob.session.export()), "both end with the same deck");

bob.session.undo();
check(await settle(all, (s) => count(s) === 3 && title(s) === "Ada Second slide"), "undo takes back only one's own change");

// The server drops what a viewer sends. A viewer's session refuses to edit,
// so the replica is changed directly, as a page that ignored that would.
viewer.session.replica.apply([{ type: "delete_slide", slide: "slide:256" }]);
const update = viewer.session.replica.takeUpdate();
if (update) Y.applyUpdate(viewer.provider.document, update);
await delay(500);
check(await settle([ada.session, bob.session], (s) => count(s) === 3), "the server drops what a viewer sends");

for (const { provider } of [ada, bob, viewer]) provider.destroy();
console.log(failures ? `\n${failures} failed` : "\nall passed");
process.exit(failures ? 1 : 0);
