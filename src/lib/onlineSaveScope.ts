/** A launch marker is process-local and nonsecret. Character IDs are already
 *  server-unique; no account or credential data is needed for this UI gate. */
export interface OnlineSaveTarget { game: string; characterId: string }
export interface OnlineSaveScope extends OnlineSaveTarget { sessionId: number }
export interface OnlineSaveStamp { scope: OnlineSaveScope; revision: number }

const sameTarget = (a: OnlineSaveTarget | null, b: OnlineSaveTarget | null) =>
  a === null || b === null ? a === b : a.game === b.game && a.characterId === b.characterId;
const valid = (scope: OnlineSaveScope) => Number.isSafeInteger(scope.sessionId) && scope.sessionId > 0;
const validRevision = (n: number) => Number.isSafeInteger(n) && n > 0;

/** Receipts establish the exact session. Events alone never pick a new
 *  session; a read started before selection/launch or a newer event cannot
 *  put back an earlier snapshot. */
export function onlineSaveGate() {
  let target: OnlineSaveTarget | null = null;
  let session = 0, floor = 0, latestRevision = 0, generation = 0;
  let pending = false, owned = false;
  const matches = (scope: OnlineSaveScope | null | undefined): scope is OnlineSaveScope => !!scope && !!target && sameTarget(target, scope) && valid(scope);
  const current = (scope: OnlineSaveScope) => !pending && matches(scope) && session === scope.sessionId;
  const newer = (stamp: OnlineSaveStamp) => validRevision(stamp.revision) && stamp.revision > latestRevision;
  return {
    select(next: OnlineSaveTarget | null) {
      if (sameTarget(target, next)) return false;
      target = next && { ...next };
      session = 0; floor = 0; latestRevision = 0; pending = false; owned = false; generation++;
      return true;
    },
    stamp: () => generation,
    begin(): number | null {
      if (!target || pending) return null;
      floor = Math.max(floor, session);
      session = 0; latestRevision = 0; pending = true; owned = false;
      return ++generation;
    },
    awaiting: (token: number) => pending && token === generation,
    cancel(token: number) {
      if (!pending || token !== generation) return false;
      pending = false; generation++;
      return true;
    },
    started(scope: OnlineSaveScope | null, token: number) {
      if (!pending || token !== generation || !scope || !matches(scope) || scope.sessionId <= floor) return false;
      pending = false;
      session = scope.sessionId; floor = session; latestRevision = 0; owned = true; generation++;
      return true;
    },
    snapshot(stamp: OnlineSaveStamp, token: number) {
      if (pending || token !== generation || !matches(stamp.scope) || stamp.scope.sessionId < floor
        || !validRevision(stamp.revision)) return false;
      if (session === stamp.scope.sessionId) {
        if (!newer(stamp)) return false;
      } else {
        // Only the native query may establish an existing launch when mounted.
        // Never replace a just-confirmed launch with another session.
        if (owned || stamp.scope.sessionId < session) return false;
        session = stamp.scope.sessionId; floor = session; latestRevision = 0;
      }
      latestRevision = stamp.revision;
      return true;
    },
    event(stamp: OnlineSaveStamp) {
      if (!current(stamp.scope) || !newer(stamp)) return false;
      latestRevision = stamp.revision;
      return true;
    },
    current,
    owns: () => owned && !pending,
  };
}
