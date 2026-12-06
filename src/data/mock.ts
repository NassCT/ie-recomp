// Données d'exemple : dans le navigateur (npm run dev), et pour ce qui n'est pas encore lu
// par le côté Rust (feuille de route 2.3.e-4).
// Les noms et chiffres reprennent un cas réel : 3 sauvegardes, la première au chapitre 3.
import type { Game, Mod, Save, Shot } from "./types";

const hoursAgo = (h: number) => new Date(Date.now() - h * 3600_000).toISOString();

export const saves: Save[] = [
  { id: "1", player: "Mark", team: "Raimon", chapter: 3, finished: false, level: 18, members: 16, playMinutes: 760, lastPlayed: hoursAgo(2), art: "a18" },
  { id: "2", player: "Mark", copy: 1, team: "Raimon", chapter: 2, finished: false, level: 11, members: 12, playMinutes: 425, lastPlayed: hoursAgo(26), art: "a02" },
  { id: "3", player: "Mark", team: "Raimon", chapter: 1, finished: false, level: 1, members: 11, playMinutes: 12, lastPlayed: hoursAgo(24 * 38), art: "a13" },
];

export const mods: Mod[] = [
  { id: "wide", name: "mods.examples.wide.name", description: "mods.examples.wide.desc", example: true, version: "1.2", enabled: true, author: "Communauté IE Recomp" },
  { id: "fast", name: "mods.examples.fast.name", description: "mods.examples.fast.desc", example: true, version: "0.9", enabled: true, author: "Communauté IE Recomp" },
  { id: "hdfont", name: "mods.examples.hdfont.name", description: "mods.examples.hdfont.desc", example: true, version: "0.4", enabled: false, hasUpdate: true, author: "IE Recomp" },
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
  { id: "ie2fr-feu", nameKey: "games.fire", region: "FR", art: "a18", ready: true },
  { id: "ie2fr-glace", nameKey: "games.ice", region: "FR", art: "a05", ready: false },
];

export const version = { current: "0.2.0", available: "0.3.0" };
