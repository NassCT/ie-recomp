// A real picture of each special technique, taken from its own scene: the cartridges have no icon for them.
// Drawn one at a time, only for the rows one stops at, then kept on the disk: read back the next time, and drawn again
// only by another version of the launcher, whose scenes may be better.
import { launcherVersion, worldScene } from "../data/source";
import { readScene, theatre } from "./scene";

/** The picture's size, in points: twice the one of a row. */
const WIDTH = 144, HEIGHT = 108;
/** What is looked at to choose a moment: a small copy is enough. */
const LOOK = [32, 24];
const MOMENTS = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];

/** How much a picture says: its colours count, but not the grass, and hardly when it is all white or dark, or so
 *  close that one sees nothing but a surface. `across`: how many points in a line. */
export function tells(rgba: ArrayLike<number>, across: number): number {
  const n = rgba.length / 4, sum = [0, 0, 0], squares = [0, 0, 0];
  let colour = 0, white = 0, dark = 0, edges = 0;
  const away = (i: number, j: number) => (Math.abs(rgba[i] - rgba[j]) + Math.abs(rgba[i + 1] - rgba[j + 1]) + Math.abs(rgba[i + 2] - rgba[j + 2])) / 3;
  for (let i = 0; i < rgba.length; i += 4) {
    const r = rgba[i], g = rgba[i + 1], b = rgba[i + 2], most = Math.max(r, g, b), least = Math.min(r, g, b);
    if (!(g > r + 30 && g > b + 30)) colour += most - least;
    if (least > 225) white++;
    if (most < 40) dark++;
    if ((i / 4) % across) edges += away(i, i - 4);
    if (i >= 4 * across) edges += away(i, i - 4 * across);
    [r, g, b].forEach((v, k) => { sum[k] += v; squares[k] += v * v; });
  }
  const spread = sum.reduce((all, v, k) => all + Math.sqrt(Math.max(0, squares[k] / n - (v / n) ** 2)), 0) / 3;
  return ((colour / n) * (1 - white / n) * (1 - 0.7 * (dark / n)) + 0.8 * Math.min(40, spread)) * (0.5 + Math.min(1, edges / n / 40));
}

/** The moment of a scene that says best what it is, in seconds; its canvas shows it on return. */
export function bestMoment(stage: NonNullable<ReturnType<typeof theatre>>, canvas: HTMLCanvasElement, seconds: number): number {
  const look = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  let best = seconds / 3, most = -1;
  if (look) for (const part of MOMENTS) {
    stage.draw(seconds * part, [WIDTH, HEIGHT]);
    look.drawImage(canvas, 0, 0, LOOK[0], LOOK[1]);
    const score = tells(look.getImageData(0, 0, LOOK[0], LOOK[1]).data, LOOK[0]);
    if (score > most) [best, most] = [seconds * part, score];
  }
  stage.draw(best, [WIDTH, HEIGHT]);
  return best;
}

export interface Still { url: string; seconds: number }
interface Asked { key: string; read: () => Promise<ArrayBuffer>; answer: ((still: Still | null) => void)[] }

const SHELF = "stills";
/** The pictures kept by this version of the launcher; nothing where the window cannot keep any. */
const shelf = (() => {
  let open: Promise<IDBDatabase | null> | undefined;
  return () => (open ??= (async () => {
    if (typeof indexedDB === "undefined") return null;
    const mine = await launcherVersion();
    const db = await new Promise<IDBDatabase>((done, fail) => {
      const asked = indexedDB.open("wiki-stills", 1);
      asked.onupgradeneeded = () => asked.result.createObjectStore(SHELF);
      asked.onsuccess = () => done(asked.result); asked.onerror = () => fail(asked.error);
    });
    const made = await settled(db.transaction(SHELF).objectStore(SHELF).get("version"));
    if (made !== mine) {
      const all = db.transaction(SHELF, "readwrite").objectStore(SHELF);
      all.clear();
      await settled(all.put(mine, "version"));
    }
    return db;
  })().catch((e) => { console.error("Techniques' pictures are not kept", e); return null; }));
})();
const settled = <T>(asked: IDBRequest<T>) => new Promise<T>((done, fail) => { asked.onsuccess = () => done(asked.result); asked.onerror = () => fail(asked.error); });
const onShelf = async (key: string): Promise<Still | null | undefined> => {
  const db = await shelf();
  return db ? settled(db.transaction(SHELF).objectStore(SHELF).get(key)).catch(() => undefined) : undefined;
};
const keep = async (key: string, still: Still | null) => {
  const db = await shelf();
  if (db) await settled(db.transaction(SHELF, "readwrite").objectStore(SHELF).put(still, key)).catch((e) => console.error("Could not keep a technique's picture", e));
};

const known = new Map<string, Still | null>();
const waiting: Asked[] = [];
/** The one being drawn. */
let drawn: Asked | undefined;

async function take({ read }: Asked): Promise<Still | null> {
  const bytes = await read();
  if (!bytes.byteLength) return null;
  const scene = readScene(bytes), canvas = document.createElement("canvas"), stage = theatre(canvas);
  if (!stage) throw new Error("No WebGL");
  try {
    stage.show(scene);
    const seconds = bestMoment(stage, canvas, scene.seconds);
    return { url: canvas.toDataURL("image/jpeg", 0.85), seconds };
  } finally { stage.end(); }
}

async function work() {
  if (drawn) return;
  // The last one asked first: it is what is on the screen now.
  while ((drawn = waiting.pop())) {
    const { key } = drawn;
    try {
      const kept = await onShelf(key), still = kept === undefined ? await take(drawn) : kept;
      if (kept === undefined) void keep(key, still);
      known.set(key, still);
      drawn.answer.forEach((tell) => tell(still));
    } catch (e) {
      // Not kept: the row asks again the next time it is shown.
      console.error("Could not draw a technique", key, e);
    }
  }
}

/** What is known already of a technique's picture; undefined when it was never drawn. */
export const stillOf = (version: string, id: number) => known.get(`${version}:${id}`);

/** Draws the picture of a technique and tells it. Returns what forgets the wish, for a row that left. */
export function askStill(version: string, id: number, cast: { ours: number[][]; theirs: number[][] }, tell: (still: Still | null) => void): () => void {
  const key = `${version}:${id}`;
  let asked = drawn?.key === key ? drawn : waiting.find((a) => a.key === key);
  if (asked) asked.answer.push(tell);
  else waiting.push((asked = { key, read: () => worldScene(id, cast.ours, cast.theirs, version), answer: [tell] }));
  const mine = asked;
  void work();
  return () => {
    mine.answer = mine.answer.filter((t) => t !== tell);
    const at = waiting.indexOf(mine);
    if (!mine.answer.length && at >= 0) waiting.splice(at, 1);
  };
}
