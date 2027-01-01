// Keyboard and controller navigation: what the hints at the bottom of the screen promise.
//
// The arrows (the D-pad or the left stick) move the focus to the nearest control in that
// direction, or call the page's own up / down (a list whose selection moves). Enter (A) presses
// the focused control, or does the page's main action when nothing is focused; Esc (B) goes
// back; Space (X) and Delete (Y) are the page's secondary actions; the keys at the places of
// Q / E on a US keyboard (A / E on AZERTY; LB / RB) change tab (App.tsx).
// While the controls binder waits for a key or a button (pauseNavigation), nothing here acts.
// Controllers are read with the Gamepad API (standard mapping: buttons by position, A south).
import { useEffect, useRef } from "react";
import { noteInputDevice } from "./pad";
import { trapTab } from "./dialogFocus";

/** A page's actions, for the keys and buttons of its hints. */
export interface PageKeys {
  a?: () => void; x?: () => void; y?: () => void;
  /** The selection of a list, or the page's scroll; false when it is at its end: the focus moves instead. */
  up?: () => void | boolean; down?: () => void | boolean;
  /** up and down go through the page wherever the focus is (it scrolls), not only from its list. */
  scrolls?: boolean;
  /** Esc (B) inside the page (a picture shown large): true when it handled it. */
  back?: () => boolean;
  /** Left / right, LB / RB and the tab keys inside the page (the previous or next picture
   *  shown large): true when it handled them, else they move the focus or change tab. */
  side?: (step: 1 | -1) => boolean;
}

let page: PageKeys = {};
/** X and Y of the dialog over the page (the on-screen keyboard). */
let sheet: PageKeys | null = null;
type Field = HTMLInputElement | HTMLTextAreaElement;
/** Opens the on-screen keyboard of a field (components/PadDialogs.tsx). */
let openField: ((field: Field) => void) | null = null;
export function setFieldOpener(open: ((field: Field) => void) | null) { openField = open; }
let paused = false;

type ModalCloser = { id: number; close: () => void };
let nextCloserId = 1;
const modalClosers: ModalCloser[] = [];

const focusable = "button:not([disabled]), [role=button][tabindex='0'], [role=switch][tabindex='0'], [role=slider][tabindex='0'], input:not([type=hidden]):not([disabled]), textarea:not([disabled]), select, summary, a[href]";

const layerSelector = ".modal:not([hidden]), [role='dialog']:not([hidden]), [role='alertdialog']:not([hidden]), .menu:not([hidden]), .game-info:not([hidden])";
const dialogSelector = ".modal:not([hidden]), [role='dialog']:not([hidden]), [role='alertdialog']:not([hidden]), .game-info:not([hidden])";

/** The topmost open overlay (modal, dialog, alertdialog, menu, or game info), if any. */
export function topLayer(): HTMLElement | null {
  if (typeof document === "undefined") return null;
  const layers = document.querySelectorAll<HTMLElement>(layerSelector);
  return layers.length ? layers[layers.length - 1] : null;
}

/** A dialog or menu is currently open over the page. */
export const modalOpen = () => !!topLayer();

/** A blocking dialog (excluding simple dropdown menus and search) is currently open. */
export function blockingDialogOpen(): boolean {
  if (typeof document === "undefined") return false;
  const dialogs = document.querySelectorAll<HTMLElement>(dialogSelector);
  for (const el of dialogs) {
    if (!el.classList.contains("search-box")) return true;
  }
  return false;
}

/** Whether page-level left/right (or LB/RB, Q/E) navigation may fire: allowed when no overlay is
 *  open, or when the Gallery screenshot lightbox itself is the topmost layer. */
export function canPageSide(): boolean {
  const top = topLayer();
  return !top || top.classList.contains("shot-view");
}

/** The page takes LB / RB (or the tab keys) for itself: true when it did. */
export const pageSide = (step: 1 | -1) => canPageSide() && !!page.side?.(step);

/** The controls binder takes every key and button while it waits for one. */
export function pauseNavigation(on: boolean) { paused = on; }
export const navigationPaused = () => paused;

/** Replaces the active page's key handlers (used by `usePageKeys` and unit tests). */
export function setPageKeys(keys: PageKeys) { page = keys; }

/** Gives the page's actions while it is shown (the latest render's). */
export function usePageKeys(keys: PageKeys) {
  useEffect(() => {
    page = keys;
    return () => { if (page === keys) page = {}; };
  });
}

/** The same for a dialog, while it is open. */
export function useSheetKeys(keys: PageKeys) {
  useEffect(() => {
    sheet = keys;
    return () => { if (sheet === keys) sheet = null; };
  });
}

/** Registers a close callback on the LIFO modal stack (closed on Esc / gamepad B). */
export function pushModalClose(close: () => void): () => void {
  const id = nextCloserId++;
  modalClosers.push({ id, close });
  return () => {
    const i = modalClosers.findIndex((c) => c.id === id);
    if (i >= 0) modalClosers.splice(i, 1);
  };
}

/** Handles Esc / gamepad B: closes the topmost registered modal first, then page.back(), else fallback. */
export function dispatchBack(fallback?: () => void): boolean {
  const top = modalClosers[modalClosers.length - 1];
  if (top) {
    top.close();
    return true;
  }
  if (page.back?.()) return true;
  if (fallback) {
    fallback();
    return true;
  }
  return false;
}

/** Registers an open modal so Esc and gamepad B close it uniformly (topmost modal first). */
export function useModalClose(onClose: () => void, active = true) {
  const ref = useRef(onClose);
  ref.current = onClose;
  useEffect(() => {
    if (!active) return;
    return pushModalClose(() => ref.current());
  }, [active]);
}

/** The chosen row of a page's list. */
const chosen = ".row.picked, .row.selected";

type Dir = "up" | "down" | "left" | "right";

/** Where the focus may go: the open dialog or menu, else the whole window. */
function scope(): ParentNode {
  return topLayer() ?? document;
}

/** In a folded part, which the browser still gives a size: it cannot take the focus. */
function folded(el: Element): boolean {
  const part = el.closest("details:not([open])");
  return !!part && !(el.matches("summary") && el.parentElement === part && !part.parentElement?.closest("details:not([open])"));
}

function visible(el: Element): boolean {
  if (folded(el)) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < window.innerHeight;
}

/** Shows the focus ring until the mouse is used again. Only moving the focus (arrows, Tab, a controller) shows it: the
 *  browser's own :focus-visible also lit it after Esc or any other key, so the styles do not use it (base.css). */
function focus(el: HTMLElement) {
  document.documentElement.classList.add("key-nav");
  el.focus();
  el.scrollIntoView({ block: "nearest" });
}

/** What scrolls up and down around a control, inside the open dialog or the window. */
function scroller(el: HTMLElement): HTMLElement | null {
  const root = scope();
  for (let p = el.parentElement; p && p !== root && p !== document.body; p = p.parentElement)
    if (p.scrollHeight > p.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(p).overflowY)) return p;
  return null;
}

/** Moves the focus to the closest control in that direction. Up and down first go through what scrolls around it, shown or
 *  not yet: else a bar under it would take the focus, and its end could never be reached. */
function move(dir: Dir) {
  const all = [...scope().querySelectorAll<HTMLElement>(focusable)].filter(visible);
  let from = document.activeElement instanceof HTMLElement && all.includes(document.activeElement) ? document.activeElement : null;
  // The list's chosen row stands for the focus: left and right leave it at once.
  if (!from && (dir === "left" || dir === "right")) from = all.find((el) => el.matches(chosen)) ?? null;
  if (!from) {
    // Nothing focused yet: the chosen item of the page, else its first control under the tabs.
    const picked = all.find((el) => el.matches(chosen)) ?? all.find((el) => el.matches(".picked, .selected, .on:not(.nav .sk):not(.tbar *)")) ?? all.find((el) => !el.closest(".tbar, .nav"));
    if (picked) focus(picked);
    return;
  }
  const around = dir === "up" || dir === "down" ? scroller(from) : null;
  const inside = around ? [...around.querySelectorAll<HTMLElement>(focusable)].filter((el) => el.getClientRects().length > 0 && !folded(el)) : [];
  const best = closest(inside, from, dir) ?? closest(all, from, dir);
  if (best) focus(best);
}

function closest(all: HTMLElement[], from: HTMLElement, dir: Dir): HTMLElement | null {
  const a = from.getBoundingClientRect();
  const ax = a.left + a.width / 2, ay = a.top + a.height / 2;
  let best: HTMLElement | null = null, score = Infinity;
  for (const el of all) {
    if (el === from) continue;
    const b = el.getBoundingClientRect();
    const bx = b.left + b.width / 2, by = b.top + b.height / 2;
    // Along the direction (must be ahead) and across it (counts more: stay in the column or row).
    const along = dir === "up" ? a.top - b.bottom : dir === "down" ? b.top - a.bottom : dir === "left" ? a.left - b.right : b.left - a.right;
    const ahead = dir === "up" ? by < ay - 1 : dir === "down" ? by > ay + 1 : dir === "left" ? bx < ax - 1 : bx > ax + 1;
    if (!ahead) continue;
    const across = dir === "up" || dir === "down" ? Math.abs(bx - ax) : Math.abs(by - ay);
    const s = Math.max(0, along) + 2 * across;
    if (s < score) { score = s; best = el; }
  }
  return best;
}

/** A list of the Settings pages (pages/settings/rows.tsx): it is moved through like a button, its
 *  choice opens with Enter, Space or a click. */
const settingList = (t: EventTarget | null): t is HTMLSelectElement => t instanceof HTMLSelectElement && t.hasAttribute("data-list");
const typing = (t: EventTarget | null) =>
  t instanceof HTMLTextAreaElement || (t instanceof HTMLSelectElement && !settingList(t)) || (t instanceof HTMLInputElement && t.type !== "checkbox");
/** A controller cannot open a list: A takes its next choice, the first after the last. */
export function nextChoice(list: HTMLSelectElement) {
  const n = list.options.length;
  for (let step = 1; step <= n; step++) {
    const i = (list.selectedIndex + step) % n;
    if (list.options[i].disabled) continue;
    // React reads a change made by hand only through the element's own setter.
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")!.set!.call(list, list.options[i].value);
    list.dispatchEvent(new Event("change", { bubbles: true }));
    return;
  }
}
const activeInScope = (): HTMLElement | null => {
  const el = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  if (!el || el === document.body) return null;
  const s = scope();
  return s === document || s.contains(el) ? el : null;
};
/** A list item (a save, a mod, a screenshot): pressing it does the page's main action on it. */
const onItem = () => document.activeElement instanceof HTMLElement && document.activeElement.matches(".row, .shot");
/** Enter (A) does the page's main action: nothing is focused, an item of its list is, or the tab
 *  of the page itself, which keeps the focus after a click on it. */
const onPage = () => !activeInScope() || onItem() || !!document.activeElement?.matches(".nav .sk.on");

/** A controller moves a slider by its own step, or by a twentieth of a long one. */
export function slide(range: HTMLInputElement, by: 1 | -1) {
  const min = Number(range.min || 0), max = Number(range.max || 100), step = Number(range.step) || 1;
  const jump = Math.max(step, Math.round((max - min) / 20 / step) * step);
  const next = Math.min(max, Math.max(min, Number(range.value) + by * jump));
  if (next === Number(range.value)) return;
  // React reads a change made by hand only through the element's own setter.
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(range, String(next));
  range.dispatchEvent(new Event("input", { bubbles: true }));
}
const writable = (el: HTMLElement | null): el is Field =>
  (el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !["checkbox", "radio", "range", "file", "button", "submit", "color"].includes(el.type))) && !el.readOnly;

function arrow(dir: Dir) {
  // Something that turns with left / right (figures in 3D) takes them, from a controller too.
  const held = dir === "left" || dir === "right" ? activeInScope() : null;
  if (held?.matches("[role=slider]")) { held.dispatchEvent(new KeyboardEvent("keydown", { key: dir === "left" ? "ArrowLeft" : "ArrowRight", bubbles: true })); return; }
  if ((dir === "left" || dir === "right") && pageSide(dir === "left" ? -1 : 1)) return;
  if (held?.matches("input[type=range]")) { slide(held as HTMLInputElement, dir === "left" ? -1 : 1); return; }
  // Up and down go through the page's list while nothing else is focused, the focus following it; at its end, and from
  // the controls around it, they move the focus. In the list of a page's parts, they go through that one.
  const at = activeInScope();
  if ((dir === "up" || dir === "down") && page[dir] && !modalOpen() && !at?.closest(".side-menu") && (page.scrolls || onPage())) {
    const row = !!at?.matches(".row");
    if (page[dir]!() !== false) {
      if (row) requestAnimationFrame(() => { const now = document.querySelector<HTMLElement>(chosen); if (now) focus(now); });
      return;
    }
    if (!row && !page.scrolls) document.querySelector<HTMLElement>(chosen)?.focus({ preventScroll: true });
  }
  move(dir);
}

/** The keys and the controller for the whole window. `onBack` is Esc (B), `onTab` LB / RB,
 *  `onMode` the controller's View (Select) button: Solo or Multiplayer. */
export function useNavigation(onBack: () => void, onTab: (step: 1 | -1) => void, onMode?: () => void) {
  useEffect(() => {
    const goBack = () => dispatchBack(onBack);
    const onKey = (e: KeyboardEvent) => {
      if (paused) return;
      if (e.key === "Tab") {
        document.documentElement.classList.add("key-nav");
        const top = topLayer();
        // Explicit dialog hooks handle this first; older overlay components
        // must not allow Tab to activate a control behind the modal either.
        if (top) trapTab(top, e);
        return;
      }
      // Enter is often the confirmation key of the Japanese/other IME.
      if (e.isComposing || e.keyCode === 229 || e.defaultPrevented) return;
      if (e.key === "Escape") {
        if (goBack()) e.preventDefault();
        return;
      }
      if (e.ctrlKey || e.metaKey || e.altKey || typing(e.target)) return;
      const dirs: Record<string, Dir> = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
      const onSwitch = e.target instanceof HTMLElement && e.target.getAttribute("role") === "switch";
      // Prevent Enter/Space from activating a background element that kept focus behind an open modal.
      if (modalOpen() && (e.key === "Enter" || e.key === " ") && !activeInScope()) {
        e.preventDefault();
        move("down");
        return;
      }
      // A range (volume, music position) keeps its own left / right.
      if (dirs[e.key] && !(e.target instanceof HTMLInputElement && (e.key === "ArrowLeft" || e.key === "ArrowRight"))) {
        e.preventDefault();
        arrow(dirs[e.key]);
      } else if (!modalOpen() && e.key === "Enter" && onPage() && page.a) {
        e.preventDefault();
        page.a();
      } else if (!modalOpen() && e.key === " " && page.x && !(e.target instanceof HTMLInputElement) && !onSwitch) {
        e.preventDefault();
        page.x();
      } else if (!modalOpen() && e.key === "Delete" && page.y) {
        e.preventDefault();
        page.y();
      }
    };
    const onMouse = () => document.documentElement.classList.remove("key-nav");
    const onMove = (e: MouseEvent) => { if (Math.abs(e.movementX) + Math.abs(e.movementY) > 2) onMouse(); };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onMouse);
    window.addEventListener("mousemove", onMove);

    // Controllers: read on each frame only while a gamepad is connected and the window is visible and in front: the
    // launcher stays open behind the game, which has the same controller.
    const held = new Map<string, number>();
    let frame = 0;
    // What is held when the window comes back was pressed for the game: nothing until it is released.
    let fresh = false;
    const activePads = () => {
      const pads = (navigator.getGamepads?.() ?? []).filter((p): p is Gamepad => !!p);
      // One without the standard mapping may rest with a stick at its end: only when it is alone.
      const known = pads.filter((p) => p.mapping === "standard");
      return known.length ? known : pads.slice(0, 1);
    };
    const stopLoop = () => {
      if (frame) { cancelAnimationFrame(frame); frame = 0; }
      fresh = false;
    };
    const poll = () => {
      frame = 0;
      if (document.hidden) { fresh = false; return; }
      const pads = activePads();
      if (!pads.length) { fresh = false; return; }
      frame = requestAnimationFrame(poll);
      if (paused || !document.hasFocus()) { fresh = false; return; }
      const used = pads.find((p) => p.buttons.some((btn) => btn.pressed || btn.value > 0.5) || p.axes.some((a) => Math.abs(a) > 0.6));
      const b = (i: number) => pads.some((p) => p.buttons[i]?.pressed);
      const ax = (i: number, side: 1 | -1) => pads.some((p) => (p.axes[i] ?? 0) * side > 0.6);
      const state: Record<string, boolean> = {
        a: b(0), b: b(1), x: b(2), y: b(3), lb: b(4), rb: b(5), view: b(8),
        up: b(12) || ax(1, -1), down: b(13) || ax(1, 1), left: b(14) || ax(0, -1), right: b(15) || ax(0, 1),
      };
      const now = performance.now();
      if (!fresh) {
        fresh = true;
        held.clear();
        for (const [name, on] of Object.entries(state)) if (on) held.set(name, Infinity);
        return;
      }
      if (used) {
        noteInputDevice("gamepad", used.id);
        document.documentElement.classList.add("key-nav");
      }
      for (const [name, on] of Object.entries(state)) {
        if (!on) { held.delete(name); continue; }
        const since = held.get(name);
        const repeats = name === "up" || name === "down" || name === "left" || name === "right";
        if (since !== undefined && !(repeats && now - since > 380)) continue;
        held.set(name, since === undefined ? now : now - 380 + 110); // first repeat after 380 ms, then every 110 ms
        if (repeats) arrow(name as Dir);
        else if (name === "a") {
          const active = activeInScope();
          if (!modalOpen() && onPage() && page.a) page.a();
          else if (active instanceof HTMLSelectElement) nextChoice(active);
          else if (writable(active) && openField) openField(active);
          else if (active) active.click();
          else move("down");
        } else if (name === "b") goBack();
        else if (name === "x") { if (sheet) sheet.x?.(); else if (!modalOpen()) page.x?.(); }
        else if (name === "y") { if (sheet) sheet.y?.(); else if (!modalOpen()) page.y?.(); }
        else if (name === "lb") { if (!pageSide(-1) && !modalOpen()) onTab(-1); }
        else if (name === "rb") { if (!pageSide(1) && !modalOpen()) onTab(1); }
        else if (name === "view") { if (!modalOpen()) onMode?.(); }
      }
    };
    const syncLoop = () => {
      if (document.hidden || !activePads().length) stopLoop();
      else if (!frame) frame = requestAnimationFrame(poll);
    };
    window.addEventListener("gamepadconnected", syncLoop);
    window.addEventListener("gamepaddisconnected", syncLoop);
    document.addEventListener("visibilitychange", syncLoop);
    syncLoop();
    return () => {
      stopLoop();
      window.removeEventListener("gamepadconnected", syncLoop);
      window.removeEventListener("gamepaddisconnected", syncLoop);
      document.removeEventListener("visibilitychange", syncLoop);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mousedown", onMouse);
      window.removeEventListener("mousemove", onMove);
    };
  }, [onBack, onTab, onMode]);
}
