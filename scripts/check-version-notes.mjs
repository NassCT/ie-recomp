// The version in src-tauri/Cargo.toml must have its section in CHANGELOG.md: raising the
// number and writing what it changes go together (the release notes come from it).
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { notesFor } from "./release-notes.mjs";

const root = join(import.meta.dirname, "..");
const version = readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)[1];
try {
  notesFor(readFileSync(join(root, "CHANGELOG.md"), "utf8"), version);
  console.log(`Release notes for ${version}: ready.`);
} catch (e) { console.error(`✗ ${e.message}`); process.exit(1); }
