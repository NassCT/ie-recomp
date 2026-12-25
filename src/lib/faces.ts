// The players' faces, read from the cartridge when they are shown: asked together, the last ones
// first (a list scrolled fast shows where it stops), and kept until another game is opened.
import { useEffect, useState } from "react";
import { worldFaces } from "../data/source";

const BATCH = 40;
const known = new Map<number, string | null>();
const waiting = new Map<number, Set<(face: string | null) => void>>();
let game: string | null = null;
let turn = 0;
let busy = false;

/** The faces belong to this game: those of another are forgotten. */
export function facesOf(id: string) {
  if (game === id) return;
  game = id;
  turn++;
  known.clear();
}

async function read() {
  if (busy) return;
  busy = true;
  await Promise.resolve(); // every face of the page asks first
  while (waiting.size) {
    const uids = [...waiting.keys()].slice(-BATCH), mine = turn;
    let faces: Record<number, string> | null = null;
    try { faces = await worldFaces(uids); } catch (e) { console.error("Could not read the faces", e); }
    if (mine !== turn) continue; // another game was opened meanwhile
    for (const uid of uids) {
      const face = faces?.[uid] ?? null;
      if (faces) known.set(uid, face); // a failed reading is tried again the next time
      waiting.get(uid)?.forEach((tell) => tell(face));
      waiting.delete(uid);
    }
  }
  busy = false;
}

/** A player's face: undefined while it is read, null when the game has none. */
export function useFace(uid: number): string | null | undefined {
  const [, show] = useState(0);
  useEffect(() => {
    if (known.has(uid)) return;
    const tell = () => show((n) => n + 1);
    const asks = waiting.get(uid) ?? new Set();
    asks.add(tell);
    waiting.set(uid, asks);
    void read();
    return () => { asks.delete(tell); if (!asks.size && waiting.get(uid) === asks) waiting.delete(uid); };
  }, [uid]);
  return known.get(uid);
}
