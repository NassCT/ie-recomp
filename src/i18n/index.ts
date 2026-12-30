// Launcher translations: one JSON file per language in ./locales.
// English is the reference: any sentence missing from a
// language shows in English. Adding a language: docs/adding-a-language.md.
import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import type { Language } from "../data/types";
import { startLanguage } from "../lib/firstLanguage";
import { createCatalogStore, initialLocale, localeSwitcher } from "./lazyCatalogs";
import englishFile from "./locales/en.json";
import metadata from "virtual:locale-metadata";

/** The languages of the project: those of the supported cartridges, complete and checked by
 *  `npm run check-i18n`. Every other file of ./locales is a community language. */
export const fullLanguages = ["en", "fr", "it", "ja", "es", "de"];

// English is the static fallback. Every other catalog is a separate lazy chunk;
// build-time metadata is derived with the same validation, including credits.
const files = import.meta.glob<{ default: Record<string, unknown> }>(["./locales/*.json", "!./locales/en.json"]);
const loaders = Object.fromEntries(Object.entries(files).map(([path, load]) => [path.match(/\/([\w-]+)\.json$/)![1], load]));
const store = createCatalogStore(englishFile, loaders);
export const resources = store.loaded;

const known: Language[] = metadata.filter(({ code }) => store.accepts(code)).map(({ code, done, authors }) => {
  const name = new Intl.DisplayNames([code], { type: "language" }).of(code) ?? code;
  return { code, name: name.charAt(0).toUpperCase() + name.slice(1), done, community: !fullLanguages.includes(code), authors };
});
known.sort((a, b) => Number(b.code === "en") - Number(a.code === "en") || Number(a.community) - Number(b.community) || a.name.localeCompare(b.name));

/** The languages of the Language menu: English, the project's, then the community's. */
export const languages = (): Language[] => known;

// The chosen language (Settings › Language), or the PC's at the first start (lib.rs says it is one), kept from then on.
const firstStart = (globalThis as { __ieFirstStart?: boolean }).__ieFirstStart === true;
const saved = localStorage.getItem("language");
const start = startLanguage(saved, store.accepts, firstStart, navigator.language, fullLanguages);
if (firstStart && !saved) localStorage.setItem("language", start);

/** main.tsx waits for the selected catalog and i18next before rendering any
 * page, preventing an English flash or raw translation keys at launch. */
export const localeReady = initialLocale(start, store.load).then(async (active) => {
  document.documentElement.lang = active;
  await i18n.use(initReactI18next).init({
    resources: Object.fromEntries(Object.entries(resources).map(([c, r]) => [c, { translation: r }])),
    lng: active,
    fallbackLng: "en",
    interpolation: { escapeValue: false }, // React already escapes the text
    returnNull: false,
  });
});

/** The pause menu's language for a launcher language (`[ui] language` in ie2firestorm.ini): the
 *  same one, whatever the game has; every kit shows its menu in English for one it lacks. */
export const gameLanguageOf = (code: string) => code.toLowerCase();

// Game configuration sync must not complete in the opposite order to the UI.
// Native IPC may be slow: do not keep the language menu waiting for it.
let gameWrite: Promise<unknown> = Promise.resolve();
function followGameLanguage(code: string) {
  gameWrite = gameWrite.then(async () => {
    if (i18n.language !== code) return;
    const source = await import("../data/source");
    if (i18n.language === code) await source.setGameSettings({ "ui.language": gameLanguageOf(code) });
  }).catch(() => {});
}

const choose = localeSwitcher(async (code) => {
  await localeReady;
  return store.load(code);
}, async (code, catalog) => {
  if (!i18n.hasResourceBundle(code, "translation")) i18n.addResourceBundle(code, "translation", catalog);
  await i18n.changeLanguage(code);
  localStorage.setItem("language", code);
  document.documentElement.lang = code;
  followGameLanguage(code);
});

/** Changes the launcher only when the requested complete catalog is ready. */
export function setLanguage(code: string) {
  void choose(code);
}

export default i18n;
