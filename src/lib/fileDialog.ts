// The system's file dialogs, or the launcher's own (components/PadDialogs.tsx) when the player holds a controller:
// nothing moves with one in the system's. Same calls and same answers as @tauri-apps/plugin-dialog.
import type { ConfirmDialogOptions, OpenDialogOptions, SaveDialogOptions } from "@tauri-apps/plugin-dialog";
import { holdsPad } from "./pad";

export interface PadDialogs {
  open: (options: OpenDialogOptions) => Promise<string | null>;
  save: (options: SaveDialogOptions) => Promise<string | null>;
  confirm: (text: string, options: ConfirmDialogOptions) => Promise<boolean>;
}
let own: PadDialogs | null = null;
/** Given by the component that draws them, while it is there. */
export function setPadDialogs(dialogs: PadDialogs | null) { own = dialogs; }

const mine = () => holdsPad() ? own : null;
const system = () => import("@tauri-apps/plugin-dialog");

export async function open(options: OpenDialogOptions): Promise<string | string[] | null> {
  return mine()?.open(options) ?? (await system()).open(options);
}
export async function save(options: SaveDialogOptions): Promise<string | null> {
  return mine()?.save(options) ?? (await system()).save(options);
}
export async function confirm(text: string, options: ConfirmDialogOptions): Promise<boolean> {
  return mine()?.confirm(text, options) ?? (await system()).confirm(text, options);
}
