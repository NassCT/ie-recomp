// Le style des icônes de boutons : choisi dans Paramètres > Commandes, ou « Auto » (d'après la
// manette branchée : PlayStation, Nintendo, sinon Xbox ; le clavier quand il n'y a pas de manette).
import { useEffect, useState } from "react";

export type PadStyle = "xbox" | "playstation" | "nintendo" | "keyboard";
export type PadChoice = "auto" | PadStyle;
export const padChoices: PadChoice[] = ["auto", "xbox", "playstation", "nintendo", "keyboard"];

const KEY = "button-icons";
// Avant : « icones-boutons », et « clavier » pour le clavier.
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

/** Le style d'une manette d'après son nom (identifiants USB de Sony et de Nintendo). */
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

/** Le style à afficher, mis à jour quand on change le réglage ou qu'on branche une manette. */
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
