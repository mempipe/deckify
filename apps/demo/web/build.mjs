// Build the browser bundle.
//
//   node web/build.mjs
//
// Needs a built @mempipe/deckify-editor. Writes web/dist/: the page's script
// bundled with the editor, and the WebAssembly module beside it, where the
// engine looks for it.

import { copyFileSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { build } from "esbuild";

const web = dirname(fileURLToPath(import.meta.url));
const dist = join(web, "dist");

// The samples the page lists: every fixture deck.
const fixtures = join(web, "../fixtures");
const samples = ["generated", "real-world"].flatMap((dir) =>
  readdirSync(join(fixtures, dir)).filter((name) => name.endsWith(".pptx")).sort().map((name) => `${dir}/${name}`),
);

rmSync(dist, { recursive: true, force: true });
await build({
  entryPoints: [{ in: join(web, "browser-demo.tsx"), out: "browser-demo" }],
  absWorkingDir: web,
  outdir: dist,
  bundle: true,
  format: "esm",
  jsx: "automatic",
  // React's development build is several times slower to load and to run.
  define: { "process.env.NODE_ENV": '"production"', SAMPLES: JSON.stringify(samples) },
  minify: true,
  logLevel: "warning",
});
copyFileSync(
  fileURLToPath(import.meta.resolve("@mempipe/deckify-editor/deckify_engine_wasm_bg.wasm")),
  join(dist, "deckify_engine_wasm_bg.wasm"),
);

const size = (path) => {
  const bytes = readFileSync(path);
  return `${(statSync(path).size / 1024).toFixed(0)} KiB raw, ${(gzipSync(bytes, { level: 9 }).length / 1024).toFixed(0)} KiB gzip`;
};
for (const name of readdirSync(dist).sort()) {
  console.log(`${name}: ${size(join(dist, name))}`);
}
