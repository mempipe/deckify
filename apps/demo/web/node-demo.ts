// Every fixture deck through the WebAssembly module, in Node: it opens, the
// deck reads, every slide draws, and with no edit the export is the deck's
// own bytes. Exits non-zero on any failure.
//
//   node web/node-demo.ts

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { loadDeckEngine } from "@mempipe/deckify-editor/engine";
import { alone } from "@mempipe/deckify-editor/session";

const engine = await loadDeckEngine(readFileSync(fileURLToPath(import.meta.resolve("@mempipe/deckify-editor/deckify_engine_wasm_bg.wasm"))));
const fixtures = fileURLToPath(new URL("../fixtures", import.meta.url));
let failed = 0;
for (const dir of ["generated", "real-world"]) {
  for (const name of readdirSync(join(fixtures, dir)).filter((n) => n.endsWith(".pptx")).sort()) {
    const bytes = new Uint8Array(readFileSync(join(fixtures, dir, name)));
    try {
      const session = alone(engine, bytes);
      const slides = session.slides;
      if (slides.length !== session.deck.slides.length) throw new Error(`${slides.length} drawings for ${session.deck.slides.length} slides`);
      if (!isDeepStrictEqual(session.export(), bytes)) throw new Error("an unedited export differs from the deck");
      session.replica.free();
      console.log(`ok ${dir}/${name}: ${slides.length} slides`);
    } catch (e) {
      failed += 1;
      console.log(`FAIL ${dir}/${name}: ${(e as Error).message}`);
    }
  }
}
process.exit(failed ? 1 : 0);
