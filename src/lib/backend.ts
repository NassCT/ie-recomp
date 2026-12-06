// Bridge to the Rust side (Tauri). Outside Tauri (browser, tests), nothing breaks: the window
// buttons simply do nothing.
import { getCurrentWindow } from "@tauri-apps/api/window";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const win = {
  minimize: () => inTauri && getCurrentWindow().minimize(),
  toggleMaximize: () => inTauri && getCurrentWindow().toggleMaximize(),
  close: () => inTauri && getCurrentWindow().close(),
  startDragging: () => inTauri && getCurrentWindow().startDragging(),
};
