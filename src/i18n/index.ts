// Traductions du launcher : un fichier JSON par langue dans ./locales.
// Le français est la langue de référence : toute phrase absente d'une langue
// s'affiche en français. Ajouter une langue : docs/ajouter-une-langue.md.
import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import type { Language } from "../data/types";

// Charge automatiquement tous les fichiers de ./locales (fr.json, en.json, es.json…).
const files = import.meta.glob<{ default: Record<string, unknown> }>("./locales/*.json", { eager: true });

export const resources: Record<string, Record<string, unknown>> = {};
for (const [path, mod] of Object.entries(files)) {
  const code = path.match(/\/([\w-]+)\.json$/)![1];
  resources[code] = mod.default;
}

/** Les clés « feuilles » d'un fichier (home.continue…), pluriels regroupés. */
export function leafKeys(obj: unknown, prefix = ""): string[] {
  if (typeof obj !== "object" || obj === null) return [prefix];
  return Object.entries(obj as Record<string, unknown>).flatMap(([k, v]) =>
    leafKeys(v, prefix ? `${prefix}.${k}` : k));
}
const base = (k: string) => k.replace(/_(zero|one|two|few|many|other)$/, "");

/** Avancement de chaque langue par rapport au français, pour le menu Langue. */
export function languages(): Language[] {
  const ref = new Set(leafKeys(resources.fr).map(base));
  return Object.entries(resources).map(([code, res]) => {
    const have = new Set(leafKeys(res).map(base));
    const done = Math.round((100 * [...ref].filter((k) => have.has(k)).length) / ref.size);
    const name = new Intl.DisplayNames([code], { type: "language" }).of(code) ?? code;
    return { code, name: name.charAt(0).toUpperCase() + name.slice(1), done };
  }).sort((a, b) => (a.code === "fr" ? -1 : b.code === "fr" ? 1 : a.name.localeCompare(b.name)));
}

// La langue choisie (avant : la clé « langue »).
const saved = localStorage.getItem("language") ?? localStorage.getItem("langue");
i18n.use(initReactI18next).init({
  resources: Object.fromEntries(Object.entries(resources).map(([c, r]) => [c, { translation: r }])),
  lng: saved && resources[saved] ? saved : "fr",
  fallbackLng: "fr",
  interpolation: { escapeValue: false }, // React protège déjà le texte
  returnNull: false,
});

export function setLanguage(code: string) {
  localStorage.setItem("language", code);
  localStorage.removeItem("langue");
  void i18n.changeLanguage(code);
  document.documentElement.lang = code;
}

export default i18n;
