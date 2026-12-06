// The text of a launcher release, in every language (scripts/notes-lib.mjs):
//   node scripts/release-notes.mjs 0.1.7 > notes.md
import { releaseText } from "./notes-lib.mjs";

const version = process.argv[2];
if (!version) { console.error("usage: node scripts/release-notes.mjs X.Y.Z"); process.exit(2); }
try {
  process.stdout.write(releaseText(version));
} catch (e) { console.error(`✗ ${e.message}`); process.exit(1); }
