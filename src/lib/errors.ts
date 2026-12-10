// Errors from the Rust side: a JSON string {"code", "params", "message"} (src-tauri/src/error.rs).
import { idLabel } from "../data/source";
// The text shown is the translation of `errors.<code>`, otherwise the English `message`, otherwise
// the raw text (an error from the browser or a library).
import type { TFunction } from "i18next";

interface Fail { code: string; params?: Record<string, string>; message?: string }

function parse(text: string): Fail | null {
  if (!text.startsWith("{")) return null;
  try {
    const v = JSON.parse(text) as Fail;
    return typeof v?.code === "string" ? v : null;
  } catch { return null; }
}

/** The text to show the player for an error (thrown by a command, or the `error` of an event). */
export function errorText(e: unknown, t: TFunction): string {
  const raw = (e instanceof Error ? e.message : String(e ?? "")).replace(/^Error: /, "");
  const f = parse(raw);
  if (!f) return raw;
  const key = `errors.${f.code}`;
  // Versions are sent as ids ("fire", "fireEu"): shown by their name in the player's language,
  // with their region ("Firestorm · EU").
  const params = { ...f.params };
  for (const k of ["given", "wanted"]) if (params[k]) params[k] = idLabel(t, String(params[k]));
  const text = t(key, { ...params, defaultValue: "" });
  return text && text !== key ? text : f.message || f.code;
}

/** The code of an error from the Rust side ("prepare.alreadyRunning"), or null. */
export function errorCode(e: unknown): string | null {
  return parse((e instanceof Error ? e.message : String(e ?? "")).replace(/^Error: /, ""))?.code ?? null;
}
