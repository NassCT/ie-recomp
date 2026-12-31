// Folds the title bar step by step until it fits (lib/fit.ts).
import { useLayoutEffect, type RefObject } from "react";
import { firstFit } from "../lib/fit";
import { isMobileLayout, MOBILE_LAYOUT } from "../lib/mobile";

/** Between the last tab and what follows: slanted, both would touch otherwise. */
const AFTER_TABS = 6;

/** The parts of the bar one after the other, without one over the next or out of the window. */
function barFits(bar: HTMLElement): boolean {
  // The tabs slide in when the side changes (account.css): measured where they will stop.
  const nav = bar.querySelector(".nav");
  const slid = nav ? new DOMMatrix(getComputedStyle(nav).transform).m41 : 0;
  const boxes = [...bar.querySelectorAll<HTMLElement>(".brand, button")].map((b) => {
    const r = b.getBoundingClientRect(), tab = !!nav?.contains(b), by = tab ? slid : 0;
    return { left: r.left - by, right: r.right - by, width: r.width, tab };
  }).filter((r) => r.width);
  // The search shrinks by itself: its name whole, or not at all.
  const name = bar.querySelector<HTMLElement>(".search > span");
  if (name && name.scrollWidth > name.clientWidth + 1) return false;
  const follows = (r: (typeof boxes)[number], before: (typeof boxes)[number]) => r.left >= before.right + (before.tab && !r.tab ? AFTER_TABS : -3);
  return boxes.every((r, i) => !i || follows(r, boxes[i - 1])) && (!boxes.length || boxes[boxes.length - 1].right <= bar.getBoundingClientRect().right + 1);
}

/** Folds the bar as little as possible, again whenever its width or what it says (`says`) changes. */
export function useBarFit(ref: RefObject<HTMLElement | null>, says: string) {
  useLayoutEffect(() => {
    const bar = ref.current;
    if (!bar) return;
    const fit = () => { if (isMobileLayout()) { delete bar.dataset.fit; return; } firstFit((step) => { bar.dataset.fit = Array.from({ length: step }, (_, i) => i + 1).join(" "); }, () => barFits(bar)); };
    fit();
    let frame = 0;
    const later = () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(fit); };
    const width = new ResizeObserver(later);
    width.observe(bar);
    // A part that comes late (the account's badge), another theme, its letters.
    const parts = new MutationObserver(later);
    parts.observe(bar, { childList: true, subtree: true });
    const mobile = matchMedia(MOBILE_LAYOUT);
    mobile.addEventListener("change", later);
    window.addEventListener("launcher-settings", later);
    document.fonts?.addEventListener("loadingdone", later);
    return () => {
      cancelAnimationFrame(frame); width.disconnect(); parts.disconnect();
      mobile.removeEventListener("change", later);
      window.removeEventListener("launcher-settings", later);
      document.fonts?.removeEventListener("loadingdone", later);
    };
  }, [ref, says]);
}
