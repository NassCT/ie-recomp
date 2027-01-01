// Preparation state for every way a cartridge is chosen. The adapter owns the
// actual job ID and retains its terminal outcome; events are hints, not the
// only source of truth when an Android activity/window is recreated.
import { useCallback, useEffect, useRef, useState } from "react";
import { inTauri } from "./backend";
import { isAndroidLauncher } from "./mobile";
import { errorCode } from "./errors";
import type { AddFor } from "./cartridges";
import { cancelPrepare, mockDetected, mockPrepError, mockPrepStep, prepareGame, prepareStatus, type PrepDone, type PrepStatus, type PrepStep, type NativeCompileMeasurement } from "../data/source";

export interface PrepClock {
  baseMs: number; at: number; observedOnly: boolean;
  /** Exact service time at its last native record; do not extrapolate. */
  native?: boolean;
}

export interface Prep {
  busy: boolean;
  cancelling: boolean;
  /** True while we cannot verify the preparation's actual native state. */
  unknown: boolean;
  jobId: number | null;
  step: PrepStep | null;
  detected: string | null;
  error: string | null;
  asked: AddFor | null;
  adding: boolean;
  clock: PrepClock | null;
}

export interface PrepActions {
  start: (cartridge?: string, opts?: { any?: boolean; asked?: AddFor | null; reprepareCode?: string }) => void;
  cancel: () => void;
  clearError: () => void;
  refresh: () => void;
}

export interface PrepEvents {
  ready: (p: Prep) => void;
  failed: (error: string, p: Prep) => void;
  cancelled: (p: Prep) => void;
  /** Refresh actual readiness after a lost process/result; do not claim success. */
  recovered: () => void;
}

export function monotonicNow(): number { return typeof performance !== "undefined" ? performance.now() : Date.now(); }
export function elapsedMs(clock: PrepClock | null, now: number): number | null {
  return clock ? Math.max(0, clock.native ? clock.baseMs : clock.baseMs + Math.max(0, now - clock.at)) : null;
}
export function elapsedLabel(ms: number): string {
  const s = Math.floor(Math.max(0, ms) / 1000), h = Math.floor(s / 3600);
  const two = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${two(Math.floor(s / 60))}:${two(s % 60)}`;
}

/** Exact native duration is an elapsed service observation, not an estimate.
 * Missing/unsafe values remain unknown; an earlier native sample cannot
 * overwrite a later one during reconnect. */
export function nativeClock(value: unknown, at: number, previous?: PrepClock | null): PrepClock | null {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0 || !Number.isFinite(at)) return null;
  if (previous?.native && previous.baseMs > value) return null;
  return { baseMs: value, at, observedOnly: false, native: true };
}

/** Android count is optional and is never converted to an overall percent.
 * Byte lengths refer to completed generated C units, not elapsed time. */
export function androidCompileMeasurement(step: PrepStep | null, android: boolean, unknown: boolean): NativeCompileMeasurement | null {
  if (!android || unknown || step?.step !== "compile") return null;
  const m = step.compileMeasurement;
  if (!m || typeof m !== "object" || typeof m.cacheVerified !== "boolean") return null;
  const numbers = [m.attempt, m.completed, m.total, m.reused, m.sourceBytesDone, m.sourceBytesTotal];
  if (!numbers.every((n) => Number.isSafeInteger(n) && n >= 0)) return null;
  if (m.attempt < 1 || m.attempt > 2 || m.total < 1 || m.total > 0x7fffffff
      || m.completed > m.total || m.reused > m.completed || m.sourceBytesDone > m.sourceBytesTotal
      || (m.completed === 0 && m.sourceBytesDone !== 0)
      || (m.completed === m.total && m.sourceBytesDone !== m.sourceBytesTotal)) return null;
  return m;
}

/** PC reports measured bytes/files through its established Step contract.
 * Android's exact unit count is separate; no native percentage or ETA. */
export function measuredPreparation(step: PrepStep | null, android: boolean): { fraction: number | null; files: { done: number; total: number; threads: number; reused: number } | null } {
  if (android || !step || step.step === "done" || !Number.isFinite(step.progress) || step.progress < 0 || step.progress > 1)
    return { fraction: null, files: null };
  // Only these engine reports count actual bytes/files. Some steps report 0 or
  // 1 as boundary signals, not measured partial progress.
  if (!["verify", "pack", "download", "verifyDownload", "compile"].includes(step.step))
    return { fraction: null, files: null };
  let files = null;
  if (step.step === "compile") {
    const m = /^(\d+)\|(\d+)(?:\|(\d+)(?:\|(\d+))?)?$/.exec(step.detail);
    const total = m ? Number(m[1]) : 0, threads = m ? Number(m[2]) : 0;
    if (!Number.isSafeInteger(total) || total < 1 || !Number.isSafeInteger(threads) || threads < 1)
      return { fraction: null, files: null };
    // Files differ: the progress is a part of the work, the fourth number how many files that is.
    const done = Math.min(total, m?.[4] ? Number(m[4]) : Math.round(step.progress * total));
    // Counted by several workers at once: it may be a file ahead.
    files = { done, total, threads, reused: Math.min(done, Number(m?.[3] ?? 0)) };
  }
  return { fraction: step.progress, files };
}

/** The time left of the compilation, from the pace of the last minute: null until that says something.
 * Files differ, so it is an estimate, told as one; the steps after it take seconds. */
export class CompilePace {
  private total = -1;
  private seen: { done: number; files: number; reused: number; at: number }[] = [];
  /** `done` of `total`, in files or in bytes; `files` finished so far, `reused` of them taken from
   * an earlier preparation, in no time. Another `total` is another work. */
  left(done: number, total: number, files: number, reused: number, now: number): number | null {
    if (!(total > 0) || !(done >= 0) || done > total || !(reused >= 0) || reused > files || !Number.isFinite(now)) return null;
    const last = this.seen[this.seen.length - 1];
    // Another game, a retry, or minutes without news (the phone slept): the pace is measured again.
    if (last && (total !== this.total || done < last.done || reused < last.reused || now < last.at || now - last.at > 120_000)) this.seen = [];
    this.total = total;
    if (!last || !this.seen.length || now - last.at >= 500 || done !== last.done) this.seen.push({ done, files, reused, at: now });
    // The minute's first reading is the last one before it began.
    while (this.seen.length > 2 && this.seen[1].at <= now - 60_000) this.seen.shift();
    const from = this.seen[0], made = done - from.done, time = now - from.at;
    if (done === total || time < 20_000 || made < total * 0.01) return null;
    // Mostly files taken from before: that pace says nothing of those to compile.
    if ((reused - from.reused) * 2 > files - from.files) return null;
    return (total - done) * time / made;
  }
}

export const phaseSteps = [
  { id: "cartridge", steps: ["read", "verify", "copy", "pack", "extract"] },
  { id: "translate", steps: ["download", "verifyDownload", "installCompiler", "recompile"] },
  { id: "compile", steps: ["compile"] },
  { id: "link", steps: ["link", "done"] },
] as const;
export function preparationPhase(step: PrepStep | null): number {
  return step ? phaseSteps.findIndex((p) => (p.steps as readonly string[]).includes(step.step)) : -1;
}

function mockAsked(): AddFor | null {
  if (inTauri) return null;
  const a = typeof location !== "undefined" ? new URLSearchParams(location.search).get("asked") : null;
  return a ? { family: a[0] === "Y" ? "ie1" : "ie2", side: a[0] === "Y" ? null : a[2] === "B" ? "ice" : "fire", from: a } : null;
}

const idle: Prep = { busy: false, cancelling: false, unknown: false, jobId: null, step: null, detected: null, error: null, asked: null, adding: false, clock: null };
const validId = (id: number | null | undefined): id is number => Number.isSafeInteger(id) && Number(id) > 0;

/** High-water mark of the native adapter's jobs. One outcome per job; an
 * older event/status response cannot finish or resurrect a newer operation. */
export class PreparationOrder {
  private latest = 0;
  private ended = 0;
  accept(id: number): boolean {
    if (!validId(id) || id < this.latest || id <= this.ended) return false;
    this.latest = id;
    return true;
  }
  finish(id: number): boolean {
    if (!this.accept(id)) return false;
    this.ended = id;
    return true;
  }
  get last(): number { return this.latest; }
  get completed(): number { return this.ended; }
}

export type PrepStatusAction = "attach" | "unattached" | "terminal" | "unknown" | "recovered" | "idle" | "ignore";
/** A snapshot can arrive late, during a local start, or after a missed terminal
 * event. Keep this policy pure so the important races can be exercised. */
export function prepStatusAction(s: PrepStatus, current: Pick<Prep, "jobId" | "busy">, pending: boolean, order: PreparationOrder): PrepStatusAction {
  if (s.running) {
    if (!validId(s.jobId)) return pending ? "ignore" : "unattached";
    return s.jobId < order.last || s.jobId <= order.completed ? "ignore" : "attach";
  }
  if (s.terminal && validId(s.terminal.jobId)) {
    const id = s.terminal.jobId;
    if (id < order.last || id <= order.completed || (pending && id <= order.last && id !== current.jobId))
      return current.busy || pending ? "ignore" : s.unknown ? "unknown" : "idle";
    return "terminal";
  }
  if (s.unknown) return "unknown";
  if (pending) return "ignore";
  return current.busy || s.nativeRecovered ? "recovered" : "idle";
}

export function usePreparation(events: PrepEvents): Prep & PrepActions {
  const [state, setState] = useState<Prep>(() => ({
    ...idle, unknown: inTauri, ...(!inTauri ? { busy: !!mockPrepStep, step: mockPrepStep,
      detected: mockDetected, error: mockPrepError, asked: mockAsked(), adding: !!mockAsked() } : {}),
  }));
  // Synchronous ref updates prevent a second click before React renders.
  const now = useRef(state);
  const on = useRef(events);
  on.current = events;
  const order = useRef(new PreparationOrder());
  const revision = useRef(0);
  const query = useRef(0);
  const checking = useRef(false);
  const mounted = useRef(true);
  const nativeRecovered = useRef(false);
  const pending = useRef<symbol | null>(null);
  const patch = useCallback((p: Partial<Prep>) => {
    const n = { ...now.current, ...p };
    now.current = n;
    revision.current++;
    if (mounted.current) setState(n);
  }, []);

  const attach = useCallback((id: number, clock?: PrepClock | null) => {
    if (!order.current.accept(id)) return false;
    const old = now.current;
    if (old.jobId !== id) {
      // Preserve the actual local picker context only for a locally requested
      // start that has not yet received its native job ID.
      const local = old.busy && old.jobId === null && pending.current !== null;
      patch({ ...idle, busy: true, jobId: id,
        asked: local ? old.asked : null, adding: local ? old.adding : false,
        clock: clock ?? (local ? old.clock : { baseMs: 0, at: monotonicNow(), observedOnly: true }) });
    } else if (clock) {
      patch({ clock });
    }
    return true;
  }, [patch]);

  const finish = useCallback((done: PrepDone, detected?: string | null) => {
    const id = done.jobId;
    if (!attach(id) || !order.current.finish(id)) return;
    const ended = { ...now.current, detected: detected ?? now.current.detected };
    if (done.ok) {
      const measured = nativeClock(done.nativeElapsedMs, monotonicNow(), ended.clock);
      if (measured) ended.clock = measured;
    }
    pending.current = null;
    patch({ ...idle, ...(done.ok || done.cancelled ? {} : { error: done.error ?? "?" }) });
    if (done.recovered) on.current.recovered();
    else if (done.ok) on.current.ready(ended);
    else if (done.cancelled) on.current.cancelled(ended);
    else on.current.failed(done.error ?? "?", ended);
  }, [attach, patch]);

  const reconcile = useCallback((s: PrepStatus) => {
    switch (prepStatusAction(s, now.current, pending.current !== null, order.current)) {
      case "unattached":
        // Native compiler observed while its tracker is being reattached. No
        // real cancel ID/step is known, so show the uncertainty, not idle.
        patch({ ...idle, busy: true, unknown: true,
          clock: now.current.jobId === null ? now.current.clock ?? { baseMs: 0, at: monotonicNow(), observedOnly: true }
            : { baseMs: 0, at: monotonicNow(), observedOnly: true } });
        return;
      case "attach": {
        if (!validId(s.jobId)) return;
        const at = monotonicNow(), old = now.current;
        const previous = old.jobId === s.jobId ? old.clock : null;
        const native = nativeClock(s.step?.nativeElapsedMs, at, previous);
        if (!native && previous?.native && typeof s.step?.nativeElapsedMs === "number"
            && Number.isSafeInteger(s.step.nativeElapsedMs) && s.step.nativeElapsedMs >= 0
            && s.step.nativeElapsedMs < previous.baseMs) {
          if (s.unknown) patch({ unknown: true }); // hide the previous live metrics
          return; // stale phase/count sample
        }
        const measured = s.elapsedMs;
        const observed = measured !== null && Number.isFinite(measured) && measured >= 0
          ? { baseMs: Math.max(measured, previous?.native ? 0 : elapsedMs(previous, at) ?? 0), at,
              observedOnly: s.observedOnly || isAndroidLauncher() }
          : null;
        // A missing phase/status must not reset an already observed service time.
        const clock = native ?? (previous?.native ? previous : observed);
        if (attach(s.jobId, clock)) patch({ busy: true, cancelling: s.cancelling || now.current.cancelling,
          unknown: s.unknown, step: s.step ?? now.current.step, detected: s.detected ?? now.current.detected });
        return;
      }
      case "terminal":
        if (s.terminal) finish(s.terminal, s.detected);
        if (!now.current.busy && !pending.current) patch({ unknown: s.unknown });
        return;
      case "unknown": patch({ unknown: true }); return;
      case "recovered": {
        const lost = now.current.busy;
        if (lost) patch({ ...idle });
        else if (now.current.unknown) patch({ unknown: false });
        if (lost || !nativeRecovered.current) {
          nativeRecovered.current = true;
          if (s.nativeInterrupted) patch({ error: JSON.stringify({ code: "prepare.mobileInterrupted", params: {} }) });
          on.current.recovered();
        }
        return;
      }
      case "idle":
        if (now.current.unknown) patch({ unknown: false });
        return;
      case "ignore": return;
    }
  }, [attach, finish, patch]);

  const sync = useCallback(async () => {
    if (!inTauri || checking.current || !mounted.current) return undefined;
    checking.current = true;
    const serial = ++query.current, seen = revision.current;
    try {
      const status = await prepareStatus();
      // Events/start/cancel occurring while this query was in flight are newer.
      if (mounted.current && serial === query.current && seen === revision.current) {
        reconcile(status);
        return status.running;
      }
    } catch {
      if (mounted.current && serial === query.current && seen === revision.current) patch({ unknown: true });
    } finally { if (serial === query.current) checking.current = false; }
    return undefined;
  }, [reconcile, patch]);

  useEffect(() => {
    mounted.current = true;
    if (!inTauri) return;
    let live = true;
    const offs: (() => void)[] = [];
    const keep = (off: () => void) => { if (live) offs.push(off); else off(); };
    void import("@tauri-apps/api/event").then(async ({ listen }) => {
      if (!live) return;
      // Register both listeners before the initial state query.
      await Promise.allSettled([
        listen<PrepStep>("prepare-step", ({ payload }) => {
          if (!live || !validId(payload.jobId) || !attach(payload.jobId)) return;
          if (payload.step === "detected") patch({ busy: true, unknown: false, detected: payload.detail });
          else {
            const previous = now.current.clock;
            const clock = nativeClock(payload.nativeElapsedMs, monotonicNow(), previous);
            if (!clock && previous?.native && typeof payload.nativeElapsedMs === "number"
                && Number.isSafeInteger(payload.nativeElapsedMs) && payload.nativeElapsedMs >= 0
                && payload.nativeElapsedMs < previous.baseMs) return;
            patch({ busy: true, unknown: false, step: payload, ...(clock ? { clock } : {}) });
          }
        }).then(keep),
        listen<PrepDone>("prepare-done", ({ payload }) => { if (live) finish(payload); }).then(keep),
      ]);
      if (live) void sync();
    }).catch(() => { if (live) void sync(); });
    const resume = () => { if (!document.hidden) void sync(); };
    window.addEventListener("focus", resume);
    document.addEventListener("visibilitychange", resume);
    const interval = window.setInterval(() => {
      if (now.current.busy || now.current.unknown) void sync();
    }, 2000);
    return () => {
      live = false; mounted.current = false; query.current++; checking.current = false;
      window.clearInterval(interval); window.removeEventListener("focus", resume);
      document.removeEventListener("visibilitychange", resume); offs.forEach((f) => f());
    };
  }, [attach, finish, patch, sync]);

  const start = useCallback((cartridge?: string, opts: { any?: boolean; asked?: AddFor | null; reprepareCode?: string } = {}) => {
    if (now.current.busy || now.current.unknown || pending.current) return;
    const intent = Symbol();
    pending.current = intent;
    patch({ ...idle, busy: true, asked: opts.asked ?? null, adding: !!cartridge,
      clock: { baseMs: 0, at: monotonicNow(), observedOnly: isAndroidLauncher() } });
    prepareGame(cartridge, opts.any ?? false, opts.reprepareCode).then((id) => {
      if (pending.current !== intent || !mounted.current) return;
      if (validId(id)) attach(id);
      pending.current = null;
      void sync();
    }).catch((e) => {
      if (pending.current !== intent || !mounted.current) return;
      pending.current = null;
      const ended = now.current;
      if (errorCode(e) === "prepare.alreadyRunning") {
        patch({ ...idle, unknown: true });
        void sync().then((running) => {
          if (running === false && !now.current.busy && !now.current.unknown && !pending.current) {
            patch({ error: String(e) });
            on.current.failed(String(e), ended);
          }
        });
        return;
      }
      patch({ ...idle, error: String(e), unknown: errorCode(e) === "prepare.statusUnavailable" });
      on.current.failed(String(e), ended);
      if (now.current.unknown) void sync();
    });
  }, [attach, patch, sync]);

  const cancel = useCallback(() => {
    const id = now.current.jobId;
    if (!now.current.busy || now.current.cancelling || !validId(id)) return;
    patch({ cancelling: true });
    void cancelPrepare(id).then((asked) => {
      if (now.current.jobId !== id || !now.current.busy) return;
      if (!asked) patch({ cancelling: false });
      void sync();
    }).catch(() => {
      if (now.current.jobId === id && now.current.busy) { patch({ cancelling: false, unknown: true }); void sync(); }
    });
  }, [patch, sync]);

  return { ...state, start, cancel, clearError: () => patch({ error: null }), refresh: () => void sync() };
}
