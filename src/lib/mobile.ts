// A phone or a narrow desktop window gets a single scrolling page and a touch dock.
// Keep this query in sync with styles/mobile.css. Unlike orientation alone it
// also covers a landscape phone or tablet whose CSS width exceeds 700px.
export const MOBILE_LAYOUT = "(max-width: 700px), (pointer: coarse) and (hover: none)";
export const isMobileLayout = () => typeof matchMedia !== "undefined" && matchMedia(MOBILE_LAYOUT).matches;

/** A section changes its whole content on a phone, not just a panel in a desktop grid. */
export function resetMobileScroll() {
  if (isMobileLayout()) document.querySelector<HTMLElement>(".main")?.scrollTo({ top: 0 });
}
