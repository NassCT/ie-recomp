// A late gallery response from a previous edition (even if the player later
// returns to it) cannot replace the verified snapshot of the current view.
export function galleryReadGate(initial: string) {
  let scope = initial;
  let revision = 0;
  return {
    select(next: string) {
      if (next !== scope) { scope = next; revision++; }
    },
    begin(requested: string) {
      if (requested !== scope) return null;
      return { scope, revision: ++revision };
    },
    current(token: { scope: string; revision: number }) {
      return token.scope === scope && token.revision === revision;
    },
  };
}
