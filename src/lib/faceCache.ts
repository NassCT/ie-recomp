// Portrait requests are batched by cartridge. A response for an older generation
// may never satisfy a subscriber of a newer one, even when their UIDs are equal.
const BATCH = 40;
type Tell = () => void;
type Read = (uids: number[], version?: string) => Promise<Record<number, string>>;

export class FaceCache {
  private known = new Map<number, string | null>();
  private waiting = new Map<number, Set<Tell>>();
  private listeners = new Set<Tell>();
  private game: string | undefined;
  private turn = 0;
  private busy = false;

  private reader: Read;
  constructor(reader: Read) { this.reader = reader; }

  generation = () => this.turn;
  subscribe = (tell: Tell) => {
    this.listeners.add(tell);
    return () => { this.listeners.delete(tell); };
  };

  select(id: string) {
    if (this.game === id) return;
    this.game = id;
    this.turn++;
    this.known.clear();
    this.waiting.clear();
    this.listeners.forEach((tell) => tell());
  }

  get(uid: number) { return this.known.get(uid); }

  request(uid: number, tell: Tell): () => void {
    if (this.known.has(uid)) return () => {};
    const asks = this.waiting.get(uid) ?? new Set<Tell>();
    asks.add(tell);
    this.waiting.set(uid, asks);
    void this.read();
    return () => {
      asks.delete(tell);
      if (!asks.size && this.waiting.get(uid) === asks) this.waiting.delete(uid);
    };
  }

  private async read() {
    if (this.busy) return;
    this.busy = true;
    await Promise.resolve(); // every face of the page asks first
    while (this.waiting.size) {
      const uids = [...this.waiting.keys()].slice(-BATCH), mine = this.turn, version = this.game;
      let faces: Record<number, string> | null = null;
      try { faces = await this.reader(uids, version); } catch (e) { console.error("Could not read the faces", e); }
      if (mine !== this.turn) continue;
      for (const uid of uids) {
        const face = faces?.[uid] ?? null;
        if (faces) this.known.set(uid, face); // failed readings are retried on the next visit
        const asks = this.waiting.get(uid);
        this.waiting.delete(uid);
        asks?.forEach((tell) => tell());
      }
    }
    this.busy = false;
  }
}
