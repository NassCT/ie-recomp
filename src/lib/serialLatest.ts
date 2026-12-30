/** Serializes commands that change a native selection. A newer choice invalidates
 *  older responses immediately, and is written only after the previous native
 *  command finishes. This keeps the launcher and its displayed character in sync. */
export function serialLatest() {
  let sequence = 0;
  let tail = Promise.resolve();
  return {
    run: (work: (current: () => boolean) => Promise<void>) => {
      const mine = ++sequence;
      const current = () => mine === sequence;
      const done = tail.then(async () => { if (current()) await work(current); });
      // A failed command does not prevent the next selection from being tried.
      tail = done.catch(() => {});
      return done;
    },
    cancel: () => { sequence++; },
  };
}
