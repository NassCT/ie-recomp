// The version in src-tauri/Cargo.toml must have its notes for the players, in English and in
// every translation (src/i18n/notes/): raising the number and saying what it changes go together.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { notesDir, section } from "./notes-lib.mjs";

const root = join(import.meta.dirname, "..");
const version = readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)[1];
const missing = readdirSync(notesDir).filter((f) => f.endsWith(".md"))
  .filter((f) => !section(readFileSync(join(notesDir, f), "utf8"), version));
if (missing.length) {
  console.error(`✗ no notes for ${version} in src/i18n/notes/${missing.join(", ")}`);
  process.exit(1);
}
console.log(`Release notes for ${version}: ready.`);
