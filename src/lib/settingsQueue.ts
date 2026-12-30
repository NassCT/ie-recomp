// A single writer for rapid slider/choice changes. Only consecutive waiting
// writes for the same selected edition can be merged, never across editions.
type Values = Record<string, string>;
type Batch = { expected: string | null; changes: Values; waiters: { resolve: (value: Values) => void; reject: (error: unknown) => void }[] };

export function settingsQueue(write: (changes: Values, expected: string | null) => Promise<Values>) {
  const pending: Batch[] = [];
  const idle: (() => void)[] = [];
  let busy = false;
  async function run() {
    busy = true;
    while (pending.length) {
      const batch = pending.shift()!;
      try {
        const result = await write(batch.changes, batch.expected);
        batch.waiters.forEach(w => w.resolve(result));
      } catch (error) { batch.waiters.forEach(w => w.reject(error)); }
    }
    busy = false;
    idle.splice(0).forEach(resolve => resolve());
  }
  return {
    write(changes: Values, expected: string | null = null) {
      return new Promise<Values>((resolve, reject) => {
        const last = pending.at(-1);
        if (last && last.expected === expected) {
          Object.assign(last.changes, changes);
          last.waiters.push({ resolve, reject });
        } else pending.push({ expected, changes: { ...changes }, waiters: [{ resolve, reject }] });
        if (!busy) void run();
      });
    },
    async idle() {
      while (busy || pending.length) await new Promise<void>(resolve => idle.push(resolve));
    },
  };
}
