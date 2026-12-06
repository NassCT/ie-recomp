// D'où viennent les données : du côté Rust dans la vraie fenêtre, des exemples dans le navigateur.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { inTauri } from "../lib/backend";
import * as mock from "./mock";

// Dans le navigateur, « ?empty » dans l'adresse montre les écrans sans données (pour les captures).
const none = typeof location !== "undefined" && new URLSearchParams(location.search).has("empty");
import type { Mod, Save, Shot } from "./types";

/** Ce que renvoie la commande Rust `list_saves` (src-tauri/src/saves.rs). */
interface SaveFile {
  id: string; modified: number; playFrames: number; chapter: number; finished: boolean;
  level: number; members: number; player: string; team: string; name?: string; copy?: number;
}

// Une illustration par chapitre, en attendant celles de la cartouche (2.3.e-4, suite).
const chapterArt = ["a13", "a13", "a02", "a18", "a12", "a16", "a25", "a04", "a05", "a18", "a18"];

export function toSave(f: SaveFile): Save {
  return {
    id: f.id, player: f.player, name: f.name, copy: f.copy, team: f.team, chapter: f.chapter, finished: f.finished, level: f.level,
    members: f.members, playMinutes: Math.round(f.playFrames / 3600), lastPlayed: new Date(f.modified).toISOString(),
    art: chapterArt[f.chapter] ?? "a18",
  };
}

/** La sauvegarde que le jeu utilisera (celle de ie2.ini), ou null. */
export async function currentSave(): Promise<string | null> {
  return inTauri ? invoke<string | null>("current_save") : null;
}

/** Lance le jeu avec cette sauvegarde, ou une nouvelle partie sans sauvegarde ; renvoie la
 *  sauvegarde utilisée (erreur en texte si c'est impossible). */
export async function play(save?: string): Promise<string | null> {
  if (!inTauri) { console.info("Navigateur : le jeu se lance seulement dans la vraie fenêtre", save); return null; }
  return invoke<string>("play", { save: save ?? null });
}

/** Les captures du dossier screenshots/ du jeu, la plus récente d'abord. */
export async function loadShots(): Promise<Shot[]> {
  if (!inTauri) return none ? [] : mock.shots;
  const files = await invoke<{ id: string; path: string; modified: number }[]>("list_shots");
  return files.map((f) => ({ id: f.id, src: `${convertFileSrc(f.path)}?v=${f.modified}`, taken: new Date(f.modified).toISOString() }));
}

/** Ouvre un dossier du jeu dans l'explorateur. */
export async function openFolder(name: "shots" | "saves" | "mods" | "backups" | "logs" | "data" | "game"): Promise<void> {
  if (!inTauri) { console.info("Navigateur : ouvrir le dossier", name); return; }
  await invoke("open_folder", { name });
}

/** Les mods du dossier mods/ du jeu, les activés d'abord. */
export async function loadMods(): Promise<Mod[]> {
  return inTauri ? invoke<Mod[]>("list_mods") : none ? [] : mock.mods;
}

/** Active ou désactive un mod (liste [mods] enabled de ie2.ini). */
export async function setModEnabled(id: string, on: boolean): Promise<void> {
  if (inTauri) await invoke("set_mod_enabled", { id, on });
}

const browserOnly = (what: string) => { throw new Error(`${what} : seulement dans la vraie fenêtre`); };

export interface InstalledMod { id: string; name: string; replaced: boolean }

/** Installe un mod : le chemin donné (dossier ou .zip déposé), sinon un .zip demandé au joueur ;
 *  null s'il a annulé. Côté Rust : src-tauri/src/mods.rs. */
export async function installMod(path?: string): Promise<InstalledMod | null> {
  if (!inTauri) return browserOnly("Installer un mod");
  if (!path) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ multiple: false, directory: false, filters: [{ name: "Mod (.zip)", extensions: ["zip"] }] });
    if (typeof picked !== "string") return null;
    path = picked;
  }
  return invoke<InstalledMod>("install_mod", { path });
}

/** Désinstalle un mod (il est mis de côté dans mods/.deleted/). */
export async function uninstallMod(id: string): Promise<void> {
  if (!inTauri) return browserOnly("Désinstaller");
  await invoke("uninstall_mod", { id });
}

// ---------- gérer les sauvegardes (côté Rust : src-tauri/src/saves.rs) ----------

/** Demande un fichier .sav au joueur et l'importe ; renvoie son nom, ou null s'il a annulé. */
export async function importSave(): Promise<string | null> {
  if (!inTauri) return browserOnly("Importer");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({ multiple: false, directory: false, filters: [{ name: "Sauvegarde", extensions: ["sav"] }] });
  return path ? invoke<string>("import_save", { path }) : null;
}

export async function duplicateSave(id: string): Promise<string> {
  return inTauri ? invoke<string>("duplicate_save", { id }) : browserOnly("Dupliquer");
}

/** Donne un nom à une sauvegarde (vide : le nom de départ). */
export async function renameSave(id: string, name: string): Promise<void> {
  return inTauri ? invoke("rename_save", { id, name }) : browserOnly("Renommer");
}

/** Demande où enregistrer la copie ; renvoie false si le joueur a annulé. */
export async function exportSave(id: string): Promise<boolean> {
  if (!inTauri) return browserOnly("Exporter");
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({ defaultPath: id, filters: [{ name: "Sauvegarde", extensions: ["sav"] }] });
  if (!path) return false;
  await invoke("export_save", { id, path });
  return true;
}

export async function deleteSave(id: string): Promise<void> {
  return inTauri ? invoke("delete_save", { id }) : browserOnly("Supprimer");
}

export async function loadSaves(): Promise<Save[]> {
  if (!inTauri) return none ? [] : mock.saves;
  return (await invoke<SaveFile[]>("list_saves")).map(toSave);
}

// ---------- copies de sécurité et dossiers (côté Rust : backups.rs, migrate.rs, paths.rs) ----------
export interface BackupSettings { enabled: boolean; maxMb: number; states: boolean }
export interface BackupUsage { bytes: number; copies: number; maxMb: number }
export interface Backup { id: string; save: string; taken: number; size: number }
export interface Folders { data: string; shots: string; game: string }
export interface ImportReport { saves: number; mods: number; shots: number; settings: boolean }

const mockBackup: BackupSettings = { enabled: true, maxMb: 100, states: false };

export async function backupSettings(): Promise<[BackupSettings, BackupUsage]> {
  if (!inTauri) return [mockBackup, { bytes: 23_400_000, copies: 312, maxMb: mockBackup.maxMb }];
  return invoke("backup_settings");
}

export async function setBackupSettings(conf: BackupSettings): Promise<BackupUsage> {
  if (!inTauri) { Object.assign(mockBackup, conf); return { bytes: 23_400_000, copies: 312, maxMb: conf.maxMb }; }
  return invoke("set_backup_settings", { conf });
}

export async function listBackups(save: string): Promise<Backup[]> {
  if (!inTauri) return [0, 1, 3, 26, 50].map((h, i) => ({ id: `mark-1/${i}.sav`, save, taken: Date.now() - h * 3600_000 - 60_000, size: 65_536 }));
  return invoke("list_backups", { save });
}

export async function restoreBackup(id: string): Promise<string> {
  return inTauri ? invoke<string>("restore_backup", { id }) : browserOnly("Remettre");
}

export async function folders(): Promise<Folders> {
  if (!inTauri) return { data: "C:\\Users\\Joueur\\AppData\\Roaming\\IE Recomp", shots: "C:\\Users\\Joueur\\Pictures\\IE Recomp", game: "C:\\Users\\Joueur\\AppData\\Local\\IE Recomp" };
  return invoke("folders");
}

/** Demande l'ancien dossier du jeu et en reprend les données ; null si le joueur a annulé. */
export async function importInstall(): Promise<ImportReport | null> {
  if (!inTauri) return browserOnly("Reprendre");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({ multiple: false, directory: true });
  return path ? invoke<ImportReport>("import_install", { path }) : null;
}

// ---------- préparer le jeu (côté Rust : src-tauri/src/prepare.rs) ----------
export type Readiness = "noSdk" | "needsCartridge" | "needsBuild" | "ready";
export interface PrepStep { step: string; progress: number; detail: string }

// Dans le navigateur, « ?prep=cartridge|compile|error|kit » montre l'écran de préparation (captures).
const mockPrep = typeof location !== "undefined" ? new URLSearchParams(location.search).get("prep") : null;
export const mockPrepStep: PrepStep | null = mockPrep === "compile" ? { step: "compile", progress: 0.42, detail: "162|3" } : null;
export const mockPrepError = mockPrep === "error" ? "la compilation a échoué : détails dans logs/preparation.log" : null;

export async function readiness(): Promise<Readiness> {
  if (inTauri) return invoke<Readiness>("readiness");
  return mockPrep === "cartridge" ? "needsCartridge" : mockPrep === "kit" ? "noSdk" : mockPrep ? "needsBuild" : "ready";
}

/** Lance la préparation ; la suite arrive par les évènements `prepare-step` et `prepare-done`. */
export async function prepareGame(cartridge?: string): Promise<void> {
  if (!inTauri) return browserOnly("Préparer");
  await invoke("prepare_game", { cartridge: cartridge ?? null });
}

export async function cancelPrepare(): Promise<void> {
  if (inTauri) await invoke("cancel_prepare");
}

/** Demande la cartouche (.nds) au joueur ; null s'il a annulé. */
export async function pickCartridge(): Promise<string | null> {
  if (!inTauri) return browserOnly("Choisir la cartouche");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({ multiple: false, directory: false, filters: [{ name: "Cartouche Nintendo DS", extensions: ["nds"] }] });
  return typeof path === "string" ? path : null;
}

// ---------- mises à jour (côté Rust : src-tauri/src/updates.rs) ----------
export interface Versions { current?: string | null; latest?: string | null; notes?: string | null; date?: string | null }
export interface UpdateStatus { launcher: Versions; kit: Versions; error?: string | null }
export interface UpdateStep { step: string; progress: number }
export interface UpdateDone { target: "kit" | "launcher"; ok: boolean; version?: string | null; error?: string | null }

// Dans le navigateur, « ?update=1 » montre des mises à jour (captures).
const mockUpdate = typeof location !== "undefined" ? new URLSearchParams(location.search).get("update") : null;
const mockNotes = "## Ajouté\n- Écran de premier lancement : dépose ta cartouche, le jeu se prépare tout seul.\n- Nouvelle partie quand il n'y a pas encore de sauvegarde.\n## Corrigé\n- Les captures restent dans ton dossier Images.";

export async function updateStatus(): Promise<UpdateStatus> {
  if (inTauri) return invoke<UpdateStatus>("update_status");
  if (mockUpdate) return { launcher: { current: "0.1.0", latest: "0.1.1", notes: mockNotes }, kit: { current: "0.1.41", latest: "0.1.42", notes: mockNotes } };
  return { launcher: { current: "0.1.0", latest: "0.1.0" }, kit: { current: "0.1.41", latest: "0.1.41" } };
}

/** Lance une mise à jour ; la suite arrive par `update-step` et `update-done`. */
export async function runUpdate(target: "kit" | "launcher"): Promise<void> {
  if (!inTauri) return browserOnly("Mettre à jour");
  await invoke("update", { target });
}

/** Une version plus récente est publiée. */
export function newer(v: Versions): boolean {
  if (!v.latest) return false;
  if (!v.current) return true;
  const a = v.latest.split(/[.-]/).map(Number), b = v.current.split(/[.-]/).map(Number);
  for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  return false;
}
