// Données affichées par le launcher. Aujourd'hui des exemples (mock.ts) ;
// plus tard lues par le côté Rust (sauvegardes, succès, mods, captures).

/** Une illustration : un identifiant d'image extraite de la cartouche du joueur. */
export type ArtId = string;

export interface Save {
  id: string;
  player: string;
  team: string;
  chapter: number; // 1 à 10
  level: number;
  members: number;
  playMinutes: number;
  /** Date de la dernière partie (ISO). */
  lastPlayed: string;
  art: ArtId;
  achievements: number;
}

export interface Mod {
  id: string;
  nameKey: string;
  descKey: string;
  version: string;
  enabled: boolean;
  hasUpdate?: boolean;
  author: string;
}

export interface Achievement {
  id: string;
  icon: "save" | "flag" | "bolt" | "jersey" | "clock" | "trophy";
  /** 1 = obtenu, 0 = verrouillé, entre les deux = en cours. */
  progress: number;
}

export interface Shot {
  id: string;
  art: ArtId;
  taken: string;
}

export interface Game {
  id: string;
  nameKey: string;
  region: string;
  art: ArtId;
  ready: boolean;
}

export interface Language {
  code: string;
  /** Nom de la langue dans sa propre langue. */
  name: string;
  /** Pourcentage de clés traduites (calculé par scripts/check-i18n.mjs). */
  done: number;
}
