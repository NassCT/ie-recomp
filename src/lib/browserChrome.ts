// The launcher is an app, not a web page: no browser menu on right-click and no browser
// shortcuts (reload, print, back, find, zoom, developer tools). Text fields keep their
// right-click menu (cut, copy, paste) and their editing shortcuts.

const BLOCKED_CTRL = new Set(["r", "p", "s", "f", "g", "u", "j", "h", "o", "n", "t", "w", "+", "-", "=", "0"]);

function editable(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  if (el.isContentEditable) return true;
  if (el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLInputElement) return !["checkbox", "radio", "range", "button", "submit", "color", "file"].includes(el.type);
  return false;
}

export function blockBrowserChrome(): void {
  window.addEventListener("contextmenu", (e) => {
    if (!editable(e.target)) e.preventDefault();
  });
  window.addEventListener(
    "keydown",
    (e) => {
      const key = e.key.toLowerCase();
      const ctrl = e.ctrlKey || e.metaKey;
      const blocked =
        key === "f5" ||
        key === "f7" ||
        key === "f12" ||
        key === "browserback" ||
        key === "browserforward" ||
        key === "browserrefresh" ||
        (e.altKey && (key === "arrowleft" || key === "arrowright")) ||
        (ctrl && e.shiftKey && (key === "i" || key === "j" || key === "c" || key === "r")) ||
        (ctrl && !e.shiftKey && BLOCKED_CTRL.has(key));
      if (blocked) e.preventDefault();
    },
    { capture: true },
  );
  // Ctrl + mouse wheel zooms the page.
  window.addEventListener("wheel", (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
}
