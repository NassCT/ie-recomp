// Pont vers le côté Rust (Tauri). Hors de Tauri (navigateur, tests), rien ne casse :
// les boutons de fenêtre ne font simplement rien.
import { getCurrentWindow } from "@tauri-apps/api/window";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const win = {
  minimize: () => inTauri && getCurrentWindow().minimize(),
  toggleMaximize: () => inTauri && getCurrentWindow().toggleMaximize(),
  close: () => inTauri && getCurrentWindow().close(),
  startDragging: () => inTauri && getCurrentWindow().startDragging(),
};
