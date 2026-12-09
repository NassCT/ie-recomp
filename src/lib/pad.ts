// The button icon style: chosen in Settings > Controls, or "Auto" (from the connected
// controller: PlayStation, Nintendo, otherwise Xbox; the keyboard when there is no controller).
// The choice is also the game's ([ui] button_icons of its .ini, the pause menu's icons): the
// launcher writes it there and takes the game's when it reads the game's settings.
import { useEffect, useState } from "react";
import { setGameSettings } from "../data/source";

export type PadStyle = "xbox" | "playstation" | "nintendo" | "keyboard";
export type PadChoice = "auto" | PadStyle;
export const padChoices: PadChoice[] = ["auto", "xbox", "playstation", "nintendo", "keyboard"];

const KEY = "button-icons";
const listeners = new Set<() => void>();

export function getPadChoice(): PadChoice {
  const v = localStorage.getItem(KEY) as PadChoice | null;
  return v && padChoices.includes(v) ? v : "auto";
}
/** The player's choice; `toGame` also writes it to the game's settings. */
export function setPadChoice(c: PadChoice, toGame = true) {
  if (localStorage.getItem(KEY) !== c) {
    localStorage.setItem(KEY, c);
    listeners.forEach((f) => f());
  }
  if (toGame) setGameSettings({ "ui.button_icons": c }).catch(() => {});
}

/** The game's value, read with its settings (the pause menu may have changed it). */
export function takeGameChoice(value: string | undefined) {
  if (value && padChoices.includes(value as PadChoice)) setPadChoice(value as PadChoice, false);
}

/** A controller's style from its name (Sony and Nintendo USB identifiers). */
export function styleOf(id: string): PadStyle {
  const s = id.toLowerCase();
  // Xbox first: an Xbox pad over Bluetooth calls itself "Xbox Wireless Controller".
  if (/045e|xbox|xinput/.test(s)) return "xbox";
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
