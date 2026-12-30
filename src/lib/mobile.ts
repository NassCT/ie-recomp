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
