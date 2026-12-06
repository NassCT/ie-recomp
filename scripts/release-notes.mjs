// Release notes for the players, taken from CHANGELOG.md: the section "## [X.Y.Z]".
//   node scripts/release-notes.mjs 0.1.5 > notes.md
// Each entry keeps its title only (the bold part, or what comes before " : "), without
// roadmap references or code; the section headings (Ajouté, Corrigé…) stay. Fails if the
// version has no section or no entry: a release always says what it changes.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export function notesFor(changelog, version) {
  const lines = changelog.split(/\r?\n/);
  const start = lines.findIndex((l) => l.startsWith(`## [${version}]`));
  if (start < 0) throw new Error(`CHANGELOG.md has no section "## [${version}]"`);
  const out = [];
  for (const line of lines.slice(start + 1)) {
    if (line.startsWith("## ")) break;
    const h = line.match(/^###\s+(.+)/);
    if (h) { out.push(`## ${h[1].trim()}`); continue; }
    const item = line.match(/^-\s+(.+)/);
    if (!item) continue;
    let text = item[1];
    const bold = text.match(/^\*\*(.+?)\*\*/);
    text = bold ? bold[1] : text.split(" : ")[0];
    text = text
      .replace(/\s*\((feuille de route|fiche|fiches|demande du porteur)[^)]*\)/gi, "")
      .replace(/`([^`]*)`/g, "$1")
      .replace(/[.\s:]+$/, "")
      .trim();
    if (text) out.push(`- ${text.charAt(0).toUpperCase()}${text.slice(1)}`);
  }
  // A heading with no entry under it is dropped.
  const kept = out.filter((l, i) => !l.startsWith("## ") || (out[i + 1] && !out[i + 1].startsWith("## ")));
  if (!kept.some((l) => l.startsWith("- "))) throw new Error(`the section "## [${version}]" of CHANGELOG.md has no entry`);
  return kept.join("\n") + "\n";
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const version = process.argv[2];
  if (!version) { console.error("usage: node scripts/release-notes.mjs X.Y.Z"); process.exit(2); }
  try {
    process.stdout.write(notesFor(readFileSync(join(import.meta.dirname, "..", "CHANGELOG.md"), "utf8"), version));
  } catch (e) { console.error(`✗ ${e.message}`); process.exit(1); }
}
