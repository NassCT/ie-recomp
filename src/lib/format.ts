import type { TFunction } from "i18next";
import type { Save } from "../data/types";

/** « il y a 2 h », « hier », ou la date courte (03/12) selon la langue. */
export function ago(t: TFunction, iso: string, lang: string): string {
  const h = (Date.now() - new Date(iso).getTime()) / 3600_000;
  if (h < 1) return t("time.now");
  if (h < 24) return t("time.hours", { count: Math.floor(h) });
  if (h < 48) return t("time.yesterday");
  return new Intl.DateTimeFormat(lang, { day: "2-digit", month: "2-digit" }).format(new Date(iso));
}

/** Temps de jeu : « 12 h 40 ». */
export function playTime(t: TFunction, minutes: number): string {
  return t("time.play", { h: Math.floor(minutes / 60), m: String(minutes % 60).padStart(2, "0") });
}

/** Le nom d'une sauvegarde à l'écran : celui du joueur, ou « Mark · Chapitre 3 », puis « (Copie 2) ». */
export function saveName(t: TFunction, s: Save): string {
  const [base, copy] = saveNameParts(t, s);
  return copy ? `${base} ${copy}` : base;
}

/** Le nom et « (Copie 2) » à part, pour couper le nom sans jamais couper le numéro de copie. */
export function saveNameParts(t: TFunction, s: Save): [string, string | null] {
  const base = s.name ?? (s.chapter === 1 && s.level === 1 ? t("saves.newGame") : t("home.cardName", { player: s.player, chapter: s.chapter }));
  if (!s.copy) return [base, null];
  return [base, `(${s.copy === 1 ? t("saves.copy") : t("saves.copyN", { n: s.copy })})`];
}

/** Une taille lisible : « 64 Ko », « 23,4 Mo », « 1 Go » (virgule ou point selon la langue). */
export function size(t: TFunction, bytes: number, lang: string): string {
  const units: [string, number][] = [["gb", 1024 ** 3], ["mb", 1024 ** 2], ["kb", 1024]];
  const [unit, div] = units.find(([, d]) => bytes >= d) ?? ["kb", 1024];
  const v = bytes / div;
  const n = new Intl.NumberFormat(lang, { maximumFractionDigits: v < 10 && unit !== "kb" ? 1 : 0 }).format(v);
  return t(`size.${unit}`, { n });
}
