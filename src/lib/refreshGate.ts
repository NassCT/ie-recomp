/** Read polling must not overlap itself or overwrite a confirmed mutation with
 * an older server snapshot. A release always belongs to its own read ticket. */
export function refreshGate() {
  let revision = 0;
  let active: number | null = null;
  let mutations = 0;
  const invalidate = () => { revision++; active = null; };
  return {
    invalidate,
    mutation(change: 1 | -1) {
      mutations = Math.max(0, mutations + change);
      invalidate();
      return mutations;
    },
    begin() {
      if (mutations || active !== null) return null;
      const ticket = ++revision;
      active = ticket;
      return {
        current: () => active === ticket && revision === ticket && mutations === 0,
        finish() { if (active === ticket) active = null; },
      };
    },
  };
}
