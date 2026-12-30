import type { Game, PreparationOrigin } from "../data/types";

/** The native inventory is authoritative. Unknown/malformed values are
 * advisory only, never a compatibility rule or an automatic rebuild. */
export function readPreparationOrigin(value: unknown): PreparationOrigin | undefined {
  if (value === undefined || value === null) return undefined;
  return value === "current" || value === "different" ? value : "unknown";
}

export function canReprepare(game: Pick<Game, "built" | "playable" | "supported" | "preparationOrigin">, android: boolean): boolean {
  return android && game.built === true && game.supported !== false && game.playable !== false
    && game.preparationOrigin !== undefined;
}

/** The selected edition must still be the one whose warning was accepted
 * after the native cartridge picker returns. Rust checks this again under
 * its selection/operation lock; native code verifies the selected header. */
export function reprepareSelectionMatches(confirmed: string, selected: string | null | undefined, busy: boolean): boolean {
  return !busy && /^[A-Z0-9]{4}$/.test(confirmed) && confirmed === selected;
}
