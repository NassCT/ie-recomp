import { inTauri } from "./backend";

// A phone or a narrow desktop window gets a single scrolling page and a touch dock.
// Keep this query in sync with styles/mobile.css. Unlike orientation alone it
// also covers a landscape phone or tablet whose CSS width exceeds 700px.
export const MOBILE_LAYOUT = "(max-width: 700px), (pointer: coarse) and (hover: none)";
export const isMobileLayout = () => typeof matchMedia !== "undefined" && matchMedia(MOBILE_LAYOUT).matches;

/** A section changes its whole content on a phone, not just a panel in a desktop grid. */
export function resetMobileScroll() {
  if (isMobileLayout()) document.querySelector<HTMLElement>(".main")?.scrollTo({ top: 0 });
}

/** A narrow browser is still only a preview. Device-specific actions apply only
 *  to the real native Android host, not every small window. */
export const isAndroidHost = (native: boolean, userAgent: string) => native && /Android/i.test(userAgent);
export const isAndroidLauncher = () => isAndroidHost(inTauri, typeof navigator === "undefined" ? "" : navigator.userAgent);

/** In stacked mobile pages, show the selected record, not just its list row.
 *  On a landscape split both panes are often already visible; avoid an
 *  unnecessary jump in that case. Force is reserved for the explicit List link. */
export function revealMobile(selector: string, force = false) {
  if (!isMobileLayout()) return;
  const target = document.querySelector<HTMLElement>(selector);
  const main = document.querySelector<HTMLElement>(".main");
  if (!target || !main) return;
  const y = target.getBoundingClientRect().top;
  const view = main.getBoundingClientRect();
  if (force || y < view.top || y + 44 > view.bottom) target.scrollIntoView({ block: "start" });
}

export interface TouchViewport { height: number; top: number; bottom: number; compact: boolean }
/** Android WebView can resize only the visual viewport for the keyboard while
 *  100vh still describes its original layout. Track CSS pixels, never estimate
 *  the keyboard or alter the layout for the user's pinch-to-zoom gesture. */
export function touchViewport(layoutHeight: number, visualHeight: number, offsetTop: number, scale = 1): TouchViewport | null {
  if (![layoutHeight, visualHeight, offsetTop, scale].every(Number.isFinite) || layoutHeight <= 0 || visualHeight <= 0 || Math.abs(scale - 1) > 0.02) return null;
  const top = Math.min(layoutHeight - 1, Math.max(0, Math.round(offsetTop)));
  const height = Math.min(layoutHeight - top, Math.max(1, Math.round(visualHeight)));
  return { height, top, bottom: Math.max(0, Math.round(layoutHeight - top - height)), compact: height < 360 };
}

/** Keep bottom sheets, search and the dock in the space actually visible to a
 *  touch user. Browser/desktop fallback remains the normal dynamic viewport. */
export function bindTouchViewport(): () => void {
  if (typeof window === "undefined" || typeof matchMedia === "undefined") return () => {};
  const query = matchMedia(MOBILE_LAYOUT);
  const root = document.documentElement;
  const viewport = window.visualViewport;
  let frame = 0;
  const clear = () => {
    root.style.removeProperty("--touch-vp-height");
    root.style.removeProperty("--touch-vp-top");
    root.style.removeProperty("--touch-vp-bottom");
    delete root.dataset.compactTouchViewport;
    delete root.dataset.touchPortrait;
  };
  const update = () => {
    frame = 0;
    const layout = window.innerHeight;
    const result = query.matches ? touchViewport(layout, viewport?.height ?? layout, viewport?.offsetTop ?? 0, viewport?.scale ?? 1) : null;
    if (!result) { clear(); return; }
    root.style.setProperty("--touch-vp-height", `${result.height}px`);
    root.style.setProperty("--touch-vp-top", `${result.top}px`);
    root.style.setProperty("--touch-vp-bottom", `${result.bottom}px`);
    if (result.compact) root.dataset.compactTouchViewport = "true";
    else delete root.dataset.compactTouchViewport;
    // A soft keyboard can make a portrait layout viewport wider than tall.
    // The device orientation, not that resized rectangle, chooses the rail.
    if (window.screen.orientation?.type.startsWith("portrait")) root.dataset.touchPortrait = "true";
    else delete root.dataset.touchPortrait;
  };
  const schedule = () => { if (!frame) frame = requestAnimationFrame(update); };
  update();
  window.addEventListener("resize", schedule);
  query.addEventListener?.("change", schedule);
  viewport?.addEventListener("resize", schedule);
  viewport?.addEventListener("scroll", schedule);
  window.screen.orientation?.addEventListener?.("change", schedule);
  return () => {
    if (frame) cancelAnimationFrame(frame);
    window.removeEventListener("resize", schedule);
    query.removeEventListener?.("change", schedule);
    viewport?.removeEventListener("resize", schedule);
    viewport?.removeEventListener("scroll", schedule);
    window.screen.orientation?.removeEventListener?.("change", schedule);
    clear();
  };
}
