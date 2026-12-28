// Build the browser bundle.
//
//   node web/build.mjs
//
// Needs a built @mempipe/deckify-editor. Writes web/dist/: the page's script
// bundled with the editor, and the WebAssembly module beside it, where the
// engine looks for it.

import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { build } from "esbuild";
import { loadDeckEngine } from "@mempipe/deckify-editor/engine";

const web = dirname(fileURLToPath(import.meta.url));
const dist = join(web, "dist");

// The samples the page lists: every fixture deck.
const fixtures = join(web, "../fixtures");
const samples = ["generated", "real-world"].flatMap((dir) =>
  readdirSync(join(fixtures, dir)).filter((name) => name.endsWith(".pptx")).sort().map((name) => `${dir}/${name}`),
);

// Carlito has Calibri's widths. Fontsource publishes a file for each script.
const carlito = dirname(fileURLToPath(import.meta.resolve("@fontsource/carlito/package.json")));
const scripts = JSON.parse(readFileSync(join(carlito, "unicode.json"), "utf8"));
const fonts = Object.entries(scripts).flatMap(([script, unicodeRange]) =>
  [400, 700].flatMap((weight) =>
    ["normal", "italic"].map((style) => ({
      family: "Calibri", url: `./dist/fonts/carlito-${script}-${weight}-${style}.woff2`, weight, style, unicodeRange,
    })),
  ),
);

rmSync(dist, { recursive: true, force: true });
const { metafile } = await build({
  metafile: true,
  entryPoints: [{ in: join(web, "browser-demo.tsx"), out: "browser-demo" }],
  absWorkingDir: web,
  outdir: dist,
  bundle: true,
  format: "esm",
  jsx: "automatic",
  // React's development build is several times slower to load and to run.
  define: { "process.env.NODE_ENV": '"production"', SAMPLES: JSON.stringify(samples), FONTS: JSON.stringify(fonts) },
  minify: true,
  logLevel: "warning",
});
const wasm = join(dist, "deckify_engine_wasm_bg.wasm");
copyFileSync(fileURLToPath(import.meta.resolve("@mempipe/deckify-editor/deckify_engine_wasm_bg.wasm")), wasm);

mkdirSync(join(dist, "fonts"));
for (const { url } of fonts) copyFileSync(join(carlito, "files", basename(url)), join(dist, "fonts", basename(url)));

const engine = await loadDeckEngine(readFileSync(wasm));
const notices = [engine.notices()];
// esbuild's legal comments alone omit licenses kept in package files.
const packages = new Set([carlito]);
for (const output of Object.values(metafile.outputs)) {
  for (const input of Object.keys(output.inputs)) {
    const dir = input.match(/^.*node_modules\/(?:@[^/]+\/)?[^/]+/)?.[0];
    if (dir) packages.add(join(web, dir));
  }
}
for (const dir of [...packages].sort()) {
  const { name, version } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const files = readdirSync(dir).filter((file) => /^(licen[cs]e|copying|notice)\b/i.test(file));
  if (!files.some((file) => /^(licen[cs]e|copying)\b/i.test(file))) throw new Error(`Missing license for ${name} ${version}`);
  notices.push(`## ${name} ${version}`, ...files.map((file) => readFileSync(join(dir, file), "utf8")));
}
const samplesDir = join(fixtures, "real-world");
notices.push(
  "## Sample decks\n\nSee fixtures/real-world/README.md for provenance, including the CC0 Zenodo records.",
  "### opc-*.pptx (Open-Xml-PowerTools)",
  readFileSync(join(samplesDir, "OPEN-XML-POWERTOOLS-LICENSE"), "utf8"),
  "### python-pptx.pptx (python-pptx 1.0.2)",
  readFileSync(join(samplesDir, "PYTHON-PPTX-LICENSE"), "utf8"),
  readFileSync(join(web, "../../../LICENSE.md"), "utf8"),
);
writeFileSync(join(dist, "NOTICES.txt"), notices.join("\n\n"));

const size = (path) => {
  const bytes = readFileSync(path);
  return `${(statSync(path).size / 1024).toFixed(0)} KiB raw, ${(gzipSync(bytes, { level: 9 }).length / 1024).toFixed(0)} KiB gzip`;
};
for (const name of readdirSync(dist).filter((entry) => entry !== "fonts").sort()) {
  console.log(`${name}: ${size(join(dist, name))}`);
}
