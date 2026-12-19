// Build the package: the WebAssembly module with its JavaScript glue, then
// the TypeScript modules as JavaScript with their declarations.
//
//   node build.mjs
//
// Needs the wasm32-unknown-unknown target and wasm-bindgen-cli at the
// version in Cargo.lock. Writes src/pkg/ (wasm-bindgen output, which the
// sources import) and dist/.

import { execFileSync } from "node:child_process";
import { cpSync, readFileSync, rmSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");
const run = (cmd, args, cwd, env = process.env) => execFileSync(cmd, args, { cwd, env, stdio: "inherit" });

// rustc writes each dependency's absolute source path into the module, which
// would name the account that built it. Published bytes cannot be withdrawn.
// The encoded form keeps a path with spaces whole, and replaces any RUSTFLAGS
// set locally, which should not change what is published anyway.
const cargoHome = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: `--remap-path-prefix=${cargoHome}=/cargo` };
run("cargo", ["build", "-p", "deckify-engine-wasm", "--target", "wasm32-unknown-unknown", "--profile", "wasm"], root, env);
const metadata = execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], { cwd: root, encoding: "utf8" });
const wasm = join(JSON.parse(metadata).target_directory, "wasm32-unknown-unknown/wasm/deckify_engine_wasm.wasm");
// dist/pkg/ is a copy of src/pkg/, so a file left there would be published.
rmSync(join(here, "src/pkg"), { recursive: true, force: true });
run("wasm-bindgen", ["--target", "web", "--out-dir", join(here, "src/pkg"), wasm], root);

// A module removed from src/ must not stay importable from an earlier build.
rmSync(join(here, "dist"), { recursive: true, force: true });
run(join(here, "node_modules/.bin/tsc"), ["--project", join(here, "tsconfig.json")], here);
// The compiled modules import ./pkg/ as the sources do.
cpSync(join(here, "src/pkg"), join(here, "dist/pkg"), { recursive: true });
cpSync(join(here, "src/ui/styles.css"), join(here, "dist/ui/styles.css"));
// The package carries the repository's license beside its files.
cpSync(join(root, "LICENSE.md"), join(here, "LICENSE.md"));
// And the third-party notices the WebAssembly module embeds, as a file too.
cpSync(join(root, "crates/deckify-cli/NOTICES.md"), join(here, "NOTICES.md"));

const size = (path) => {
  const bytes = readFileSync(path);
  return `${(statSync(path).size / 1024).toFixed(0)} KiB raw, ${(gzipSync(bytes, { level: 9 }).length / 1024).toFixed(0)} KiB gzip`;
};
console.log(`deckify_engine_wasm_bg.wasm: ${size(join(here, "dist/pkg/deckify_engine_wasm_bg.wasm"))}`);
