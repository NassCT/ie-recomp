import { isMobileLayout, revealMobile } from "./mobile";

/** Virtual row geometry must match the CSS on a touch layout, not merely
 *  the smaller desktop row; otherwise overscan offsets drift down the list. */
export const editorRowHeight = (desktop: number, touch: boolean) => touch ? 48 : desktop;

export type EditorPane = "list" | "detail" | "pitch";
export const editorPaneSelector = (pane: EditorPane) => pane === "list" ? ".ed .wk-list" : pane === "pitch" ? ".ed .ed-pitch-group" : ".ed .ed-record";

/** Opening a picker reveals its list, closing returns to the edited record.
 *  Repeated item additions remain in the same picker. */
export function pickerPane(before: boolean, after: boolean): EditorPane | null {
  return before === after ? null : after ? "list" : "detail";
}

let revealTurn = 0;
export function showEditorPane(pane: EditorPane) {
  if (!isMobileLayout()) return;
  const turn = ++revealTurn;
  requestAnimationFrame(() => {
    if (turn !== revealTurn || !isMobileLayout()) return;
    const selector = editorPaneSelector(pane);
    const el = document.querySelector<HTMLElement>(selector);
    if (!el) return;
    // Focus the pane, not its search input (which would pop open the keyboard).
    el.focus({ preventScroll: true });
    revealMobile(selector, true);
  });
}

/** Input remains a draft while empty or below its minimum. Above the maximum
 *  show the actual clamped value immediately, not a misleading larger number.
 *  NFKC admits full-width decimal digits from an IME as well. */
export function editorNumber(raw: string, value: number, min: number, max: number): { text: string; gave: number; invalid: boolean } {
  const normalized = raw.normalize("NFKC").trim();
  // Pasting "-5" or "1.5" must not silently become 5 or 15.
  if (!/^\d*$/.test(normalized)) return { text: normalized.slice(0, 20), gave: value, invalid: true };
  const digits = normalized.replace(/^0+(?=\d)/, "");
  if (!digits || Number(digits) < min) return { text: digits, gave: value, invalid: true };
  const gave = Math.min(max, Number(digits));
  return { text: gave === Number(digits) ? digits : String(gave), gave, invalid: false };
}
