import type { TFunction } from "i18next";

/** « il y a 2 h », « hier », ou la date courte (03/12) selon la langue. */
export function ago(t: TFunction, iso: string, lang: string): string {
  const h = (Date.now() - new Date(iso).getTime()) / 3600_000;
  if (h < 1) return t("temps.maintenant");
  if (h < 24) return t("temps.heures", { count: Math.floor(h) });
  if (h < 48) return t("temps.hier");
  return new Intl.DateTimeFormat(lang, { day: "2-digit", month: "2-digit" }).format(new Date(iso));
}

/** Temps de jeu : « 12 h 40 ». */
export function playTime(t: TFunction, minutes: number): string {
  return t("temps.jeu", { h: Math.floor(minutes / 60), m: String(minutes % 60).padStart(2, "0") });
}
