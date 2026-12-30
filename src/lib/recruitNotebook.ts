// A player's recruitment notebook belongs to one cartridge code, never another
// edition or the saves. It is local to the launcher, and does not change the game.
import type { WikiIndex } from "./wiki";

type NotebookStorage = Pick<Storage, "getItem" | "setItem">;
const notebookKey = (version: string) => `ie.wiki.recruitNotebook.${version}`;
const marksKey = (version: string) => `ie.wiki.recruitMarks.${version}`;
const validUid = (uid: unknown): uid is number => typeof uid === "number" && Number.isInteger(uid) && uid > 0 && uid <= 0xffff;

function readIds(key: string, storage?: NotebookStorage): number[] {
  try {
    const raw = (storage ?? localStorage).getItem(key);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? [...new Set(parsed.filter(validUid))] : [];
  } catch { return []; }
}

function saveIds(key: string, ids: readonly number[], storage?: NotebookStorage) {
  try { (storage ?? localStorage).setItem(key, JSON.stringify([...new Set(ids.filter(validUid))])); }
  catch { /* private mode / quota: keep the current notebook in memory */ }
}

export const readNotebook = (version: string, storage?: NotebookStorage) => readIds(notebookKey(version), storage);
export const saveNotebook = (version: string, ids: readonly number[], storage?: NotebookStorage) => saveIds(notebookKey(version), ids, storage);
// Manual marks are separate from favorites: unbookmarking a player is not a request
// to forget a mark. They never claim anything about a game save or another edition.
export const readRecruitMarks = (version: string, storage?: NotebookStorage) => readIds(marksKey(version), storage);
export const saveRecruitMarks = (version: string, ids: readonly number[], storage?: NotebookStorage) => saveIds(marksKey(version), ids, storage);

/** Resolve bookmarks through the same safe duplicate-player aliases used by wiki links. */
export function favoritePlayers(index: WikiIndex, ids: readonly number[]): Set<number> {
  return new Set(ids.flatMap((id) => {
    const p = index.players.get(id);
    return p?.position ? [p.uid] : [];
  }));
}

export function toggleNotebook(index: WikiIndex, ids: readonly number[], id: number): number[] {
  const player = index.players.get(id);
  if (!player?.position) return [...ids];
  const matches = (uid: number) => index.players.get(uid)?.uid === player.uid;
  return ids.some(matches) ? ids.filter((uid) => !matches(uid)) : [...ids, player.uid];
}

/** No price is assumed for an unknown recruit; story-only favorites are not
 *  presented as recruitment goals. This is a budget, not the current save's progress. */
export function recruitmentBudget(index: WikiIndex, favorites: ReadonlySet<number>) {
  let recruitable = 0, knownCost = 0, unknownCost = 0;
  for (const uid of favorites) {
    const player = index.players.get(uid);
    if (!player?.spots.length) continue;
    recruitable++;
    const cost = player.search?.[1];
    if (cost && cost > 0) knownCost += cost;
    else unknownCost++;
  }
  return { recruitable, knownCost, unknownCost };
}

/** Only a player whose cartridge gives at least one recruitment spot can be marked. */
export function markedRecruits(index: WikiIndex, ids: readonly number[]): Set<number> {
  return new Set([...favoritePlayers(index, ids)].filter((id) => index.players.get(id)?.spots.length));
}

export function toggleRecruitMark(index: WikiIndex, ids: readonly number[], id: number): number[] {
  if (!index.players.get(id)?.spots.length) return [...ids];
  return toggleNotebook(index, ids, id);
}

/** A checklist over actual recruitable favorites, not an inventory or save reader.
 *  Costs and position counts are for the unmarked names only. */
export function recruitmentPlan(index: WikiIndex, favorites: ReadonlySet<number>, marked: ReadonlySet<number>) {
  const pending = new Set<number>();
  const positions = { GK: 0, DF: 0, MF: 0, FW: 0 };
  let total = 0, completed = 0;
  const canonicalMarks = markedRecruits(index, [...marked]);
  for (const uid of favoritePlayers(index, [...favorites])) {
    const p = index.players.get(uid);
    if (!p?.position || !p.spots.length) continue;
    total++;
    if (canonicalMarks.has(p.uid)) completed++;
    else { pending.add(p.uid); positions[p.position]++; }
  }
  const budget = recruitmentBudget(index, pending);
  return { total, completed, remaining: budget.recruitable, knownCost: budget.knownCost, unknownCost: budget.unknownCost, positions };
}
