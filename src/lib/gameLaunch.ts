// The launcher uses native process/lease evidence, never the resolution of
// the Play IPC itself, to decide whether the game is open.
export const launchPhases = ["idle", "starting", "accepted", "active", "closing", "failed", "unknown", "unconfirmed"] as const;
export type NativeLaunchPhase = typeof launchPhases[number];
export type LaunchPhase = NativeLaunchPhase | "checking";
export function launchPhase(value: unknown): NativeLaunchPhase {
  return typeof value === "string" && (launchPhases as readonly string[]).includes(value)
    ? value as NativeLaunchPhase : "unknown";
}
export const launchBusy = (phase: LaunchPhase): boolean =>
  phase === "checking" || phase === "starting" || phase === "accepted" || phase === "active" || phase === "closing" || phase === "unknown";

/** Labels for the same Play action, without presenting a reservation as play. */
export function launchLabel(phase: LaunchPhase | undefined, idle: string, busy: boolean): string {
  if (!busy) return idle;
  switch (phase) {
    case "active": return "home.launchActive";
    case "accepted": return "home.launchAccepted";
    case "closing": return "home.launchClosing";
    case "unknown": case "checking": return "home.launchChecking";
    case "starting": return "home.launchStarting";
    default: return "home.playing";
  }
}

type Request = { edition: string; settled: boolean; accepted: boolean; fresh: string | null };

/** A synchronous request slot and latest-only native reads. In particular,
 * an exit before the command answers must not lose the new save's name or
 * resurrect the just-finished game. Notifications only request another read. */
export function gameLaunchLifecycle(options: {
  native: boolean;
  read: () => Promise<unknown>;
  publish: (phase: LaunchPhase) => void;
  closed: (fresh: string | null, edition?: string) => void;
}) {
  let phase: LaunchPhase = options.native ? "checking" : "idle";
  let request: Request | null = null;
  let observedOpen = false;
  let revision = 0;
  let enabled = false;
  const show = (next: LaunchPhase) => {
    phase = next;
    if (enabled) options.publish(next);
  };
  const reconcile = async () => {
    if (!enabled) return;
    const turn = ++revision;
    let next: NativeLaunchPhase;
    try { next = launchPhase(await options.read()); } catch { next = "unknown"; }
    if (!enabled || turn !== revision) return;
    if (next === "active" || next === "accepted") observedOpen = true;
    if (request && !request.settled) {
      // Even native idle may precede the requested reservation. Keep the
      // request slot until its reply, but do display positive lease evidence.
      show(launchBusy(next) ? next : "starting");
      return;
    }
    const ended = !launchBusy(next);
    if (ended && (request || observedOpen)) {
      const completed = request;
      const refresh = observedOpen || !!completed?.accepted;
      request = null;
      observedOpen = false;
      show(next);
      if (refresh) options.closed(completed?.fresh ?? null, completed?.edition);
      return;
    }
    show(next);
  };
  return {
    attach() { enabled = true; options.publish(phase); },
    detach() { enabled = false; revision++; },
    busy() { return request !== null || launchBusy(phase); },
    begin(edition: string): Request | null {
      if (!enabled || request || launchBusy(phase)) return null;
      revision++; // a read started before this launch cannot release its slot
      request = { edition, settled: false, accepted: false, fresh: null };
      show("starting");
      return request;
    },
    settle(token: Request, accepted: boolean, fresh: string | null) {
      if (request !== token) return;
      token.settled = true;
      token.accepted = accepted;
      token.fresh = fresh;
      void reconcile();
    },
    // The online command's successful reply is acceptance evidence too,
    // but even a fast exit still needs a fresh native read before refreshing.
    remoteAccepted() { observedOpen = true; return reconcile(); },
    reconcile,
  };
}
