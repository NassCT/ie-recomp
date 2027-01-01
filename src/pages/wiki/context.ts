import { createContext, useContext, useState } from "react";
import type { Game, World } from "../../data/types";
import type { EditorTarget } from "../editor/context";
import type { WikiIndex } from "../../lib/wiki";

export type WikiTab = "map" | "players" | "teams" | "moves" | "items";
/** What the wiki shows: a tab and its record. On the map, `who` is the character or player looked for;
 *  among the items, `shop` lists what a shop sells. */
export interface WikiTarget { tab: WikiTab; id?: string | number; who?: number; shop?: number }

export interface WikiContext {
  /** Game code of the cartridge these records were read from. */
  version: string;
  world: World;
  index: WikiIndex;
  favorites: ReadonlySet<number>;
  toggleFavorite: (uid: number) => void;
  marked: ReadonlySet<number>;
  toggleMarked: (uid: number) => void;
  at: WikiTarget;
  /** Follows a link: Back returns to what was shown. */
  go: (to: WikiTarget) => void;
  /** Chooses in the list of the tab: nothing to come back from. */
  pick: (to: WikiTarget) => void;
  /** Changes each time a link was followed: the list then shows the record. */
  jump: number;
  nameOf: (place: string) => string;
  regionOf: (place: string) => string;
  itemName: (id: number) => string;
  /** The filters of each tab, kept from one visit to the next. */
  kept: Map<string, unknown>;
  /** The other games one can look at, and the way to a record of theirs. */
  others: readonly Game[];
  visit?: (game: string, to: WikiTarget) => void;
  /** Opens the editor on a record; none where the game cannot be edited. */
  onEdit?: (to: EditorTarget) => void;
}

export const Wiki = createContext<WikiContext | null>(null);
export const useWiki = () => useContext(Wiki)!;

/** A filter that is still there when its tab is shown again. */
export function useKept<T>(key: string, first: T): [T, (v: T) => void] {
  const { kept } = useWiki();
  const [value, set] = useState<T>(() => (kept.has(key) ? (kept.get(key) as T) : first));
  return [value, (v) => { kept.set(key, v); set(v); }];
}
