// The players' faces, read from the cartridge when they are shown: asked together, the last ones
// first (a list scrolled fast shows where it stops), and kept until another game is opened.
import { useEffect, useState, useSyncExternalStore } from "react";
import { worldFaces } from "../data/source";
import { FaceCache } from "./faceCache";

const cache = new FaceCache(worldFaces);

/** The faces belong to this game: those of another are forgotten. */
export function facesOf(id: string) { cache.select(id); }

/** A player's face: undefined while it is read, null when the game has none. */
export function useFace(uid: number): string | null | undefined {
  const turn = useSyncExternalStore(cache.subscribe, cache.generation);
  const [, show] = useState(0);
  useEffect(() => cache.request(uid, () => show((n) => n + 1)), [uid, turn]);
  return cache.get(uid);
}
