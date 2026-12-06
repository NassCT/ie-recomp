// Vérifie les fichiers de traduction (src/i18n/locales/*.json) par rapport au français.
// - clé manquante : la phrase s'affichera en français (avertissement) ;
// - clé en trop : faute de frappe ou clé supprimée du français (erreur) ;
// - variable {{...}} différente du français : erreur.
// Affiche l'avancement de chaque langue. Code de sortie 1 en cas d'erreur.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const dir = join(import.meta.dirname, "..", "src", "i18n", "locales");
const plural = /_(zero|one|two|few|many|other)$/;
const leaves = (o, p = "") =>
  typeof o !== "object" || o === null ? [[p, o]] : Object.entries(o).flatMap(([k, v]) => leaves(v, p ? `${p}.${k}` : k));
const vars = (s) => [...String(s).matchAll(/{{\s*(\w+)\s*}}/g)].map((m) => m[1]).sort().join(",");

const load = (f) => {
  try { return JSON.parse(readFileSync(join(dir, f), "utf8")); }
  catch (e) { console.error(`✗ ${f} : JSON invalide (${e.message})`); process.exit(1); }
};
const fr = new Map(leaves(load("fr.json")).map(([k, v]) => [k.replace(plural, ""), v]));
let errors = 0;

for (const f of readdirSync(dir).filter((f) => f.endsWith(".json") && f !== "fr.json").sort()) {
  const lang = new Map(leaves(load(f)).map(([k, v]) => [k.replace(plural, ""), v]));
  const missing = [...fr.keys()].filter((k) => !lang.has(k));
  const extra = [...lang.keys()].filter((k) => !fr.has(k));
  const badVars = [...lang.keys()].filter((k) => fr.has(k) && vars(fr.get(k)) !== vars(lang.get(k)));
  const pct = Math.round((100 * (fr.size - missing.length)) / fr.size);
  console.log(`${f.padEnd(10)} ${String(pct).padStart(3)} %  (${fr.size - missing.length}/${fr.size})`);
  for (const k of missing) console.log(`  ⚠ manquante : ${k}`);
  for (const k of extra) { console.log(`  ✗ en trop : ${k}`); errors++; }
  for (const k of badVars) { console.log(`  ✗ variables différentes : ${k} (français : ${vars(fr.get(k)) || "aucune"})`); errors++; }
}
if (errors) { console.error(`\n${errors} erreur(s).`); process.exit(1); }
console.log("\nTraductions valides.");
