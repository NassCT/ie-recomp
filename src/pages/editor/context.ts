import { createContext, useContext, useState } from "react";
import type { Book, Kind, Tables } from "../../lib/editorBook";

export type EditorTab = "players" | "teams" | "matches" | "moves" | "shops" | "changes";
/** A page of the editor and its record. A player is found by `uid` when the wiki leads here. */
export interface EditorTarget { tab: EditorTab; id?: number; uid?: number }

export interface EditorContext {
  book: Book;
  /** The records of a table with the changes made here. */
  list: <K extends Kind>(kind: K) => Tables[K][];
  get: <K extends Kind>(kind: K, id: number) => Tables[K] | undefined;
  /** The game's own record. */
  before: <K extends Kind>(kind: K, id: number) => Tables[K] | undefined;
  /** What differs from the game, saved or not. */
  changed: Record<Kind, Set<number>>;
  /** Not saved yet. */
  unsaved: (kind: Kind, id: number) => boolean;
  /** Changes a record; `field`: changes of one field that follow each other are undone together. */
  edit: <K extends Kind>(kind: K, id: number, change: (record: Tables[K]) => void, field?: string) => void;
  /** Puts the game's own values back. */
  reset: (kind: Kind, id: number) => void;
  at: EditorTarget;
  go: (to: EditorTarget) => void;
  pick: (id: number) => void;
  /** Changes each time a link was followed: the list then shows the record. */
  jump: number;
  kept: Map<string, unknown>;
}

export const Editing = createContext<EditorContext | null>(null);
export const useEditing = () => useContext(Editing)!;

/** A filter that is still there when its page is shown again. */
export function useKept<T>(key: string, first: T): [T, (v: T) => void] {
  const { kept } = useEditing();
  const [value, set] = useState<T>(() => (kept.has(key) ? (kept.get(key) as T) : first));
  return [value, (v) => { kept.set(key, v); set(v); }];
}
