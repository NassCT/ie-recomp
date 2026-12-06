// Données d'exemple, le temps de brancher le côté Rust (feuille de route 2.3.e-4).
// Les noms et chiffres reprennent un cas réel : 3 sauvegardes, la première au chapitre 3.
import type { Achievement, Game, Mod, Save, Shot } from "./types";

const hoursAgo = (h: number) => new Date(Date.now() - h * 3600_000).toISOString();

export const saves: Save[] = [
  { id: "1", player: "Mark", team: "Raimon", chapter: 3, level: 18, members: 16, playMinutes: 760, lastPlayed: hoursAgo(2), art: "a18", achievements: 6 },
  { id: "2", player: "Mark", team: "Raimon", chapter: 2, level: 11, members: 12, playMinutes: 425, lastPlayed: hoursAgo(26), art: "a02", achievements: 4 },
  { id: "3", player: "Mark", team: "Raimon", chapter: 1, level: 1, members: 11, playMinutes: 12, lastPlayed: hoursAgo(24 * 38), art: "a13", achievements: 1 },
];

export const mods: Mod[] = [
  { id: "wide", nameKey: "mods.exemples.wide.nom", descKey: "mods.exemples.wide.desc", version: "1.2", enabled: true, author: "Communauté IE2 Recomp" },
  { id: "fast", nameKey: "mods.exemples.fast.nom", descKey: "mods.exemples.fast.desc", version: "0.9", enabled: true, author: "Communauté IE2 Recomp" },
  { id: "hdfont", nameKey: "mods.exemples.hdfont.nom", descKey: "mods.exemples.hdfont.desc", version: "0.4", enabled: false, hasUpdate: true, author: "IE2 Recomp" },
];

// Les 23 succès d'IE2 (ie2-recomp/config/ie2fr/achievements), progression de la sauvegarde 1.
export const achievements: Achievement[] = [
  { id: "first_save", icon: "save", progress: 1 },
  ...[2, 3, 4, 5, 6, 7, 8, 9, 10].map((c) => ({ id: `chapter_${String(c).padStart(2, "0")}`, icon: "flag" as const, progress: c <= 3 ? 1 : 0 })),
  { id: "story_finished", icon: "trophy", progress: 0 },
  { id: "level_10", icon: "bolt", progress: 1 },
  { id: "level_25", icon: "bolt", progress: 18 / 25 },
  { id: "level_50", icon: "bolt", progress: 0 },
  { id: "level_75", icon: "bolt", progress: 0 },
  { id: "level_99", icon: "bolt", progress: 0 },
  { id: "members_16", icon: "jersey", progress: 1 },
  { id: "members_30", icon: "jersey", progress: 16 / 30 },
  { id: "members_50", icon: "jersey", progress: 0 },
  { id: "members_100", icon: "jersey", progress: 0 },
  { id: "play_10h", icon: "clock", progress: 1 },
  { id: "play_50h", icon: "clock", progress: 12.7 / 50 },
  { id: "play_100h", icon: "clock", progress: 0 },
];

export const shots: Shot[] = [
  { id: "s1", art: "a02", taken: hoursAgo(1) },
  { id: "s2", art: "a16", taken: hoursAgo(1.4) },
  { id: "s3", art: "a12", taken: hoursAgo(18) },
  { id: "s4", art: "a25", taken: hoursAgo(19) },
  { id: "s5", art: "a13", taken: hoursAgo(68) },
  { id: "s6", art: "a04", taken: hoursAgo(68.3) },
  { id: "s7", art: "a05", taken: hoursAgo(110) },
  { id: "s8", art: "a18", taken: hoursAgo(110.2) },
];

export const games: Game[] = [
  { id: "ie2fr-feu", nameKey: "jeux.feu", region: "FR", art: "a18", ready: true },
  { id: "ie2fr-glace", nameKey: "jeux.glace", region: "FR", art: "a05", ready: false },
];

export const version = { current: "0.2.0", available: "0.3.0" };
