import { cancelMobileTransfer, onMobileTransferProgress, receiveMobileModules, type MobileTransferProgress, type MobileTransferResult } from "../data/source";

type Backend = {
  receive: (scan: boolean) => Promise<MobileTransferResult>;
  subscribe: (cb: (progress: MobileTransferProgress) => void) => Promise<() => void>;
  cancel: () => Promise<boolean>;
};

const native: Backend = { receive: receiveMobileModules, subscribe: onMobileTransferProgress, cancel: cancelMobileTransfer };

type Job = {
  phase: "subscribing" | "receiving" | "finished";
  stoppedBeforeNative: boolean;
  stopWaiting: () => void;
  cancellation?: Promise<boolean>;
};

const cancelledBeforeNative = (): MobileTransferResult => ({ installed: [], errors: [], cancelled: true });

/** A single import/scan at a time. Listen before opening the native picker.
 * Cancel during listener setup is local and never opens a native picker.
 * Once started, wait for the real result and any in-flight cancellation
 * before allowing a new transfer. Ignore queued events from a retired job. */
export function mobileTransfer(backend: Backend = native) {
  let active: Job | null = null;
  const clean = (off: (() => void) | undefined) => { try { off?.(); } catch { /* listener cleanup must not replace the real result */ } };
  return {
    async begin(scan: boolean, onProgress: (progress: MobileTransferProgress) => void): Promise<MobileTransferResult | null> {
      if (active) return null;
      let stopWaiting = () => {};
      const stopped = new Promise<null>((resolve) => { stopWaiting = () => resolve(null); });
      const job: Job = { phase: "subscribing", stoppedBeforeNative: false, stopWaiting };
      active = job;
      let off: (() => void) | undefined;
      try {
        const subscription = backend.subscribe((p) => {
          if (active !== job || job.stoppedBeforeNative || job.phase === "finished") return;
          if (!Number.isFinite(p.percent) || !["connect", "download", "install"].includes(p.phase)) return;
          onProgress({ ...p, percent: Math.min(100, Math.max(0, Math.round(p.percent))) });
        }).then((listener) => {
          // If local cancellation won the race, unsubscribe when the native
          // registration eventually finishes; don't start a picker or leak it.
          if (job.stoppedBeforeNative || job.phase === "finished") { clean(listener); return; }
          off = listener;
        });
        try { await Promise.race([subscription, stopped]); } catch (error) {
          if (!job.stoppedBeforeNative) throw error;
        }
        if (job.stoppedBeforeNative) return cancelledBeforeNative();
        job.phase = "receiving";
        return await backend.receive(scan);
      } finally {
        job.phase = "finished";
        clean(off);
        // A cancellation from A must not be delivered to newly started B.
        if (job.cancellation) await job.cancellation.catch(() => false);
        if (active === job) active = null;
      }
    },
    cancel(): Promise<boolean> {
      const job = active;
      if (!job || job.phase === "finished") return Promise.resolve(false);
      if (job.phase === "subscribing") {
        job.stoppedBeforeNative = true;
        job.stopWaiting();
        return Promise.resolve(true);
      }
      if (job.cancellation) return job.cancellation;
      const request = Promise.resolve().then(() => backend.cancel());
      job.cancellation = request;
      // A refused/failed cancel can be retried if the same receive is alive.
      void request.then((accepted) => { if (!accepted && job.cancellation === request) job.cancellation = undefined; }, () => {
        if (job.cancellation === request) job.cancellation = undefined;
      });
      return request;
    },
  };
}
