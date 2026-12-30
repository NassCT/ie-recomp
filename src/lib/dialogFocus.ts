/** Shared keyboard focus rules for both explicit dialogs and legacy overlays. */
export const MODAL_FOCUSABLE_SELECTOR = [
  "button", "input:not([type='hidden'])", "textarea", "select", "a[href]", "summary",
  "[contenteditable='true']", "[tabindex]",
].join(", ");

export function isTabbable(el: HTMLElement): boolean {
  // Native fieldsets can disable descendants without adding a disabled attribute.
  if (el.tabIndex < 0 || el.matches(":disabled, [aria-disabled='true']") || el.closest("[hidden], [inert], [aria-hidden='true']")) return false;
  const rect = el.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return false;
  return typeof getComputedStyle === "undefined" || getComputedStyle(el).visibility === "visible";
}

/** DOM order, including native inputs and custom controls with tabindex=0. */
export function getFocusableElements(container: HTMLElement | null): HTMLElement[] {
  return container ? [...container.querySelectorAll<HTMLElement>(MODAL_FOCUSABLE_SELECTOR)].filter(isTabbable) : [];
}

export function nextTabTarget(elements: HTMLElement[], current: Element | null, shiftKey: boolean): HTMLElement | null {
  if (elements.length === 0) return null;
  const idx = current instanceof HTMLElement ? elements.indexOf(current) : -1;
  if (idx < 0) return shiftKey ? elements[elements.length - 1] : elements[0];
  return elements[(idx + (shiftKey ? -1 : 1) + elements.length) % elements.length];
}

/** Focus cannot leave the active layer, even if it originally opened without a focus hook. */
export function trapTab(node: HTMLElement, event: KeyboardEvent) {
  if (event.defaultPrevented || event.key !== "Tab") return;
  event.preventDefault();
  const target = nextTabTarget(getFocusableElements(node), document.activeElement, event.shiftKey);
  if (target) {
    // Native focus scrolling also reveals controls below a dialog's scroll fold.
    target.focus();
  } else {
    // Static or busy dialog with no enabled buttons: keep focus on the dialog.
    if (!node.hasAttribute("tabindex")) node.tabIndex = -1;
    node.focus({ preventScroll: true });
  }
}
