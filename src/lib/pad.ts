// The button icon style: chosen in Settings > Controls, or "Auto" (from the connected
// controller: PlayStation, Nintendo, otherwise Xbox; the keyboard when there is no controller).
import { useEffect, useState } from "react";

export type PadStyle = "xbox" | "playstation" | "nintendo" | "keyboard";
export type PadChoice = "auto" | PadStyle;
export const padChoices: PadChoice[] = ["auto", "xbox", "playstation", "nintendo", "keyboard"];

const KEY = "button-icons";
// Before: "icones-boutons", and "clavier" for the keyboard.
const OLD_KEY = "icones-boutons";
const listeners = new Set<() => void>();

export function getPadChoice(): PadChoice {
  const old = localStorage.getItem(OLD_KEY);
  if (old !== null) { localStorage.setItem(KEY, old === "clavier" ? "keyboard" : old); localStorage.removeItem(OLD_KEY); }
  const v = localStorage.getItem(KEY) as PadChoice | null;
  return v && padChoices.includes(v) ? v : "auto";
}
export function setPadChoice(c: PadChoice) {
  localStorage.setItem(KEY, c);
  listeners.forEach((f) => f());
}

/** A controller's style from its name (Sony and Nintendo USB identifiers). */
export function styleOf(id: string): PadStyle {
  const s = id.toLowerCase();
  if (/054c|dualsense|dualshock|playstation|wireless controller/.test(s)) return "playstation";
  if (/057e|nintendo|pro controller|joy-con/.test(s)) return "nintendo";
  return "xbox";
}

function detected(): PadStyle {
  const pad = (navigator.getGamepads?.() ?? []).find(Boolean);
  return pad ? styleOf(pad.id) : "keyboard";
}

/** The style to show, updated when the setting changes or a controller is connected. */
export function usePadStyle(): PadStyle {
  const compute = () => { const c = getPadChoice(); return c === "auto" ? detected() : c; };
  const [style, setStyle] = useState<PadStyle>(compute);
  useEffect(() => {
    const update = () => setStyle(compute());
    listeners.add(update);
    window.addEventListener("gamepadconnected", update);
    window.addEventListener("gamepaddisconnected", update);
    return () => { listeners.delete(update); window.removeEventListener("gamepadconnected", update); window.removeEventListener("gamepaddisconnected", update); };
  }, []);
  return style;
}
