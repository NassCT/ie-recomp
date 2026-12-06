// Données affichées par le launcher. Les sauvegardes sont lues par le côté Rust (source.ts) ;
// le reste est encore des exemples (mock.ts).

/** Une illustration : un identifiant d'image extraite de la cartouche du joueur. */
export type ArtId = string;

export interface Save {
  id: string;
  player: string;
  team: string;
  chapter: number; // 1 à 10
  /** L'histoire est finie (le jeu montre le chapitre 10 avec un éclair). */
  finished: boolean;
  level: number;
  members: number;
  playMinutes: number;
  /** Date de la dernière partie (ISO). */
  lastPlayed: string;
  art: ArtId;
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
  /** L'image du fichier (vraie fenêtre), sinon une illustration d'exemple. */
  src?: string;
  art?: ArtId;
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
