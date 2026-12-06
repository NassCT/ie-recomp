// Checks the translation files (src/i18n/locales/*.json) against English, the reference:
// - missing key: the sentence will show in English (warning);
// - extra key: a typo, or a key removed from English (error);
// - {{...}} variables that differ from English: error.
// Prints how complete each language is. Exit code 1 on error.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const dir = join(import.meta.dirname, "..", "src", "i18n", "locales");
const plural = /_(zero|one|two|few|many|other)$/;
const leaves = (o, p = "") =>
  typeof o !== "object" || o === null ? [[p, o]] : Object.entries(o).flatMap(([k, v]) => leaves(v, p ? `${p}.${k}` : k));
const vars = (s) => [...String(s).matchAll(/{{\s*(\w+)\s*}}/g)].map((m) => m[1]).sort().join(",");

const load = (f) => {
  try { return JSON.parse(readFileSync(join(dir, f), "utf8")); }
  catch (e) { console.error(`✗ ${f}: invalid JSON (${e.message})`); process.exit(1); }
};
const ref = new Map(leaves(load("en.json")).map(([k, v]) => [k.replace(plural, ""), v]));
let errors = 0;

for (const f of readdirSync(dir).filter((f) => f.endsWith(".json") && f !== "en.json").sort()) {
  const lang = new Map(leaves(load(f)).map(([k, v]) => [k.replace(plural, ""), v]));
  const missing = [...ref.keys()].filter((k) => !lang.has(k));
  const extra = [...lang.keys()].filter((k) => !ref.has(k));
  const badVars = [...lang.keys()].filter((k) => ref.has(k) && vars(ref.get(k)) !== vars(lang.get(k)));
  const pct = Math.round((100 * (ref.size - missing.length)) / ref.size);
  console.log(`${f.padEnd(10)} ${String(pct).padStart(3)} %  (${ref.size - missing.length}/${ref.size})`);
  for (const k of missing) console.log(`  ⚠ missing: ${k}`);
  for (const k of extra) { console.log(`  ✗ extra: ${k}`); errors++; }
  for (const k of badVars) { console.log(`  ✗ different variables: ${k} (English: ${vars(ref.get(k)) || "none"})`); errors++; }
}
if (errors) { console.error(`\n${errors} error(s).`); process.exit(1); }
console.log("\nTranslations are valid.");
