// Updates as seen by the interface (roadmap 2.3.c): the status (versions), the update in
// progress and its steps. Rust side: src-tauri/src/updates.rs.
import { useCallback, useEffect, useRef, useState } from "react";
import { inTauri } from "./backend";
import { newer, runUpdate, updateStatus, type UpdateDone, type UpdateStatus, type UpdateStep } from "../data/source";

export type Target = "kit" | "launcher";
export interface Running { target: Target; step: UpdateStep | null }

export function useUpdates() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [checking, setChecking] = useState(false);
  const [running, setRunning] = useState<Running | null>(null);
  /** The raw error (Rust JSON or text): shown with errorText (lib/errors.ts). */
  const [error, setError] = useState<string | null>(null);
  // The update in progress waits for its end (`update-done`): it is resolved from the listener.
  const waiting = useRef<((d: UpdateDone) => void) | null>(null);

  const refresh = useCallback(() => {
    setChecking(true);
    return updateStatus().then((s) => { setStatus(s); return s; }).finally(() => setChecking(false));
  }, []);
  useEffect(() => { refresh().catch((e) => console.error("Update check failed", e)); }, [refresh]);

  // Checks again on its own: every 30 minutes, and when the window comes back to the front if the
  // last check is more than 10 minutes old. One small GitHub request each time (the public API
  // allows 60 an hour); nothing while an update is running.
  const lastCheck = useRef(Date.now());
  const busy = useRef(false);
  busy.current = !!running;
  useEffect(() => {
    const check = (minAge: number) => {
      if (busy.current || Date.now() - lastCheck.current < minAge) return;
      lastCheck.current = Date.now();
      refresh().catch((e) => console.error("Update check failed", e));
    };
    const every = window.setInterval(() => check(0), 30 * 60_000);
    const onFocus = () => check(10 * 60_000);
    window.addEventListener("focus", onFocus);
    return () => { window.clearInterval(every); window.removeEventListener("focus", onFocus); };
  }, [refresh]);

  useEffect(() => {
    if (!inTauri) return;
    let offs: (() => void)[] = [];
    import("@tauri-apps/api/event").then(({ listen }) => Promise.all([
      listen<UpdateStep>("update-step", (e) => setRunning((r) => (r ? { ...r, step: e.payload } : r))),
      listen<UpdateDone>("update-done", (e) => { waiting.current?.(e.payload); waiting.current = null; }),
    ])).then((fs) => { offs = fs; });
    return () => offs.forEach((f) => f());
  }, []);

  /** One update, to the end; returns false on failure (the message is in `error`). */
  const run = useCallback((target: Target) => new Promise<boolean>((resolve) => {
    setError(null);
    setRunning({ target, step: null });
    waiting.current = (d) => {
      setRunning(null);
      if (!d.ok) setError(d.error ?? "?");
      resolve(d.ok);
    };
    runUpdate(target).catch((e) => { waiting.current = null; setRunning(null); setError(String(e)); resolve(false); });
  }), []);

  /** Everything newer: the kit first, then the launcher (which restarts). */
  const runAll = useCallback(async (onKit?: () => void) => {
    const s = status;
    if (!s) return;
    if (newer(s.kit)) {
      if (!(await run("kit"))) return;
      onKit?.();
    }
    if (newer(s.launcher)) await run("launcher");
    else await refresh();
  }, [status, run, refresh]);

  const available = status ? (newer(status.launcher) ? status.launcher.latest : newer(status.kit) ? status.kit.latest : null) : null;
  return { status, checking, running, error, refresh, run, runAll, available, setError };
}

/** A version's notes (GitHub Markdown) as plain headings and lists, without links or mentions. */
export function notesOf(md: string | null | undefined): { title?: string; items: string[] }[] {
  const out: { title?: string; items: string[] }[] = [];
  for (const raw of (md ?? "").split(/\r?\n/)) {
    const line = raw.trim()
      .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1") // [text](link) → text
      .replace(/\s+by @\S+ in \S+$/, "")        // "by @x in https://…" from generated notes
      .replace(/https?:\/\/\S+/g, "").trim();
    if (!line || line.startsWith("**Full Changelog")) continue;
    const h = line.match(/^#{1,4}\s*(.+)$/);
    if (h) { out.push({ title: h[1], items: [] }); continue; }
    const li = line.match(/^[-*]\s+(.+)$/);
    if (!out.length) out.push({ items: [] });
    out[out.length - 1].items.push(li ? li[1] : line);
  }
  return out.filter((s) => s.items.length);
}
