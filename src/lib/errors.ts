// Errors from the Rust side: a JSON string {"code", "params", "message"} (src-tauri/src/error.rs).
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
  // Versions are sent as ids ("fire", "ice"): shown by their name in the player's language.
  const params = { ...f.params };
  for (const k of ["given", "wanted"]) if (params[k]) params[k] = t(`games.${params[k]}`);
  const text = t(key, { ...params, defaultValue: "" });
  return text && text !== key ? text : f.message || f.code;
}
