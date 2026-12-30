/** One online launch owns its queue until it starts or has actually left it.
 *  Cancelling during an in-flight retry waits for the server's answer first:
 *  otherwise a late retry could put the player straight back in the queue. */
export function onlineQueueRun<T extends { status: "queued" | "started" }>(ops: {
  request: () => Promise<T>;
  leave: () => Promise<void>;
  schedule: (retry: () => void) => () => void;
  queued: (state: T) => void;
  started: (state: T) => void;
  cancelling: () => void;
  cancelled: () => void;
  failed: (error: unknown) => void;
}) {
  let phase: "new" | "request" | "waiting" | "cancelling" | "done" = "new";
  let inFlight: Promise<void> | null = null;
  let stopRetry: (() => void) | null = null;
  let cancellation = false;
  let disposed = false;
  let joined = false;
  const stop = () => { stopRetry?.(); stopRetry = null; };

  const leave = async () => {
    phase = "cancelling";
    try {
      await ops.leave();
      phase = "done";
      if (!disposed) ops.cancelled();
    } catch (e) {
      phase = "done";
      if (!disposed) ops.failed(e);
    }
  };

  const attempt = () => {
    stop();
    if (phase === "done" || inFlight || cancellation) return;
    phase = "request";
    inFlight = Promise.resolve().then(ops.request).then(async (state) => {
      if (state.status === "started") {
        // Admission won the race: the native game is already running. A cancel
        // must not claim it left the queue or remove a running session.
        phase = "done";
        ops.started(state);
      } else {
        joined = true;
        if (cancellation) await leave();
        else {
          phase = "waiting";
          if (!disposed) ops.queued(state);
          stopRetry = ops.schedule(() => { stopRetry = null; attempt(); });
        }
      }
    }).catch(async (error) => {
      if (cancellation) await leave();
      else {
        // A failed retry must not leave the player waiting indefinitely.
        if (joined) await ops.leave().catch(() => {});
        phase = "done";
        if (!disposed) ops.failed(error);
      }
    }).finally(() => { inFlight = null; });
  };

  const cancel = async () => {
    if (phase === "new" || phase === "done") return;
    if (phase === "cancelling") { await inFlight; return; }
    cancellation = true;
    stop();
    phase = "cancelling";
    if (!disposed) ops.cancelling();
    if (inFlight) await inFlight;
    else {
      inFlight = leave().finally(() => { inFlight = null; });
      await inFlight;
    }
  };

  return {
    start: () => { if (phase === "new") attempt(); },
    cancel,
    dispose: () => { disposed = true; void cancel(); },
    active: () => phase !== "new" && phase !== "done",
  };
}
