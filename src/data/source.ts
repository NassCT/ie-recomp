// D'où viennent les données : du côté Rust dans la vraie fenêtre, des exemples dans le navigateur.
import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "../lib/backend";
import * as mock from "./mock";
import type { Save } from "./types";

/** Ce que renvoie la commande Rust `list_saves` (src-tauri/src/saves.rs). */
interface SaveFile {
  id: string; modified: number; playFrames: number; chapter: number; finished: boolean;
  level: number; members: number; player: string; team: string;
}

// Une illustration par chapitre, en attendant celles de la cartouche (2.3.e-4, suite).
const chapterArt = ["a13", "a13", "a02", "a18", "a12", "a16", "a25", "a04", "a05", "a18", "a18"];

export function toSave(f: SaveFile): Save {
  return {
    id: f.id, player: f.player, team: f.team, chapter: f.chapter, finished: f.finished, level: f.level,
    members: f.members, playMinutes: Math.round(f.playFrames / 3600), lastPlayed: new Date(f.modified).toISOString(),
    art: chapterArt[f.chapter] ?? "a18",
  };
}

/** La sauvegarde que le jeu utilisera (celle de ie2.ini), ou null. */
export async function currentSave(): Promise<string | null> {
  return inTauri ? invoke<string | null>("current_save") : null;
}

/** Lance le jeu avec cette sauvegarde (erreur en texte si c'est impossible). */
export async function play(save: string): Promise<void> {
  if (!inTauri) { console.info("Navigateur : le jeu se lance seulement dans la vraie fenêtre", save); return; }
  await invoke("play", { save });
}

export async function loadSaves(): Promise<Save[]> {
  if (!inTauri) return mock.saves;
  return (await invoke<SaveFile[]>("list_saves")).map(toSave);
}
