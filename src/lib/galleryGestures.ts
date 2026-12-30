/** Pure lightbox geometry and touch arbitration. Coordinates are CSS pixels in
 *  the untransformed viewport, with a bounded transform origin in percent. */
export interface GalleryPoint { x: number; y: number }
export interface GallerySize { width: number; height: number }
export interface GalleryView extends GalleryPoint { zoom: number }
export const FIT_VIEW: Readonly<GalleryView> = { zoom: 1, x: 50, y: 50 };
export const MAX_ZOOM = 3;
const DRAG_SLOP = 8;

export const clampPercent = (n: number) => Number.isFinite(n) ? Math.min(100, Math.max(0, n)) : 50;
export const clampZoom = (n: number) => !Number.isFinite(n) || n <= 1.02 ? 1 : Math.min(MAX_ZOOM, n);
const validSize = (s: GallerySize) => Number.isFinite(s.width) && Number.isFinite(s.height) && s.width > 0 && s.height > 0;
const distance = (a: GalleryPoint, b: GalleryPoint) => Math.hypot(a.x - b.x, a.y - b.y);
const middle = (a: GalleryPoint, b: GalleryPoint) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
const percent = (p: GalleryPoint, size: GallerySize) => ({ x: p.x / size.width * 100, y: p.y / size.height * 100 });

/** Retain the image point originally underneath `from` when it is dragged or
 *  zoomed to `to`. At the edges clamp the origin; never expose extra blank
 *  space beyond the image's normal letterboxing. */
export function anchoredZoom(view: GalleryView, nextZoom: number, from: GalleryPoint, to: GalleryPoint, size: GallerySize): GalleryView {
  const z = clampZoom(nextZoom);
  if (z === 1 || !validSize(size)) return { ...FIT_VIEW };
  const a = percent(from, size), b = percent(to, size);
  const old = clampZoom(view.zoom);
  const newOrigin = (p: number, q: number, origin: number) => {
    const imagePoint = (p - (1 - old) * clampPercent(origin)) / old;
    return clampPercent((q - z * imagePoint) / (1 - z));
  };
  return { zoom: z, x: newOrigin(a.x, b.x, view.x), y: newOrigin(a.y, b.y, view.y) };
}

/** Keyboard/explicit control changes zoom around the viewport centre. */
export function stepZoom(view: GalleryView, delta: number): GalleryView {
  const center = { x: 50, y: 50 };
  return anchoredZoom(view, view.zoom + delta, center, center, { width: 100, height: 100 });
}

/** One horizontal swipe deliberately separated from tap, scroll and pinch. */
export function swipeDirection(from: GalleryPoint, to: GalleryPoint, width: number): 1 | -1 | null {
  if (!Number.isFinite(width) || width <= 0) return null;
  const dx = to.x - from.x, dy = to.y - from.y;
  const threshold = Math.max(48, Math.min(96, width * 0.16));
  return Math.abs(dx) >= threshold && Math.abs(dx) >= Math.abs(dy) * 1.35 ? (dx < 0 ? 1 : -1) : null;
}

export interface GestureResult { view?: GalleryView; tap?: GalleryPoint; swipe?: 1 | -1 }
interface Single { type: "single"; id: number; at: GalleryPoint; view: GalleryView; moved: boolean; eligible: boolean }
interface Pinch { type: "pinch"; ids: [number, number]; at: GalleryPoint; distance: number; view: GalleryView }
type Phase = Single | Pinch | { type: "blocked" };

/** This object owns only the current touch sequence. Never infer a new tap
 *  from a surviving finger after a pinch, cancellation or third touch. */
export class GalleryGesture {
  private points = new Map<number, GalleryPoint>();
  private phase: Phase = { type: "blocked" };
  private size: GallerySize = { width: 0, height: 0 };
  get active() { return this.points.size > 0; }

  reset() { this.points.clear(); this.phase = { type: "blocked" }; }

  private sameSize(size: GallerySize) {
    return validSize(size) && Math.abs(size.width - this.size.width) < 2 && Math.abs(size.height - this.size.height) < 2;
  }

  down(id: number, point: GalleryPoint, view: GalleryView, size: GallerySize) {
    if (!validSize(size) || this.points.has(id)) return;
    if (!this.active) {
      this.size = { ...size };
      this.points.set(id, point);
      this.phase = { type: "single", id, at: point, view: { ...view }, moved: false, eligible: true };
      return;
    }
    this.points.set(id, point);
    if (!this.sameSize(size) || this.points.size !== 2 || this.phase.type !== "single") {
      this.phase = { type: "blocked" };
      return;
    }
    const [a, b] = [...this.points.entries()];
    const d = distance(a[1], b[1]);
    // Two coincident pointers cannot provide a reliable magnification ratio.
    if (d < DRAG_SLOP) { this.phase = { type: "blocked" }; return; }
    this.phase = { type: "pinch", ids: [a[0], b[0]], at: middle(a[1], b[1]), distance: d, view: { ...view } };
  }

  move(id: number, point: GalleryPoint, size: GallerySize): GestureResult {
    if (!this.points.has(id)) return {};
    this.points.set(id, point);
    if (!this.sameSize(size)) { this.phase = { type: "blocked" }; return {}; }
    const phase = this.phase;
    if (phase.type === "pinch") {
      const a = this.points.get(phase.ids[0]), b = this.points.get(phase.ids[1]);
      if (!a || !b) return {};
      return { view: anchoredZoom(phase.view, phase.view.zoom * distance(a, b) / phase.distance, phase.at, middle(a, b), size) };
    }
    if (phase.type === "single" && phase.id === id) {
      phase.moved ||= distance(phase.at, point) >= DRAG_SLOP;
      if (phase.moved && phase.view.zoom > 1) return { view: anchoredZoom(phase.view, phase.view.zoom, phase.at, point, size) };
    }
    return {};
  }

  up(id: number, point: GalleryPoint, view: GalleryView, size: GallerySize): GestureResult {
    if (!this.points.has(id)) return {};
    const result = this.move(id, point, size);
    const phase = this.phase;
    this.points.delete(id);
    if (this.active) {
      // Once a pinch ends, allow its surviving finger to pan the zoomed
      // image, but never turn its release into a tap or page swipe.
      if (phase.type === "pinch" && this.points.size === 1) {
        const [remaining, at] = [...this.points.entries()][0];
        this.phase = { type: "single", id: remaining, at, view: { ...(result.view ?? view) }, moved: false, eligible: false };
      } else this.phase = { type: "blocked" };
      return result;
    }
    this.phase = { type: "blocked" };
    if (phase.type !== "single" || !phase.eligible) return result;
    if (!phase.moved) return { ...result, tap: point };
    if (phase.view.zoom === 1) {
      const swipe = swipeDirection(phase.at, point, size.width);
      if (swipe) return { ...result, swipe };
    }
    return result;
  }

  cancel(id: number) {
    // Pointer cancellation means the browser took control of the sequence
    // (vertical scroll, interruption, or capture lost). Block all survivors.
    if (!this.points.delete(id)) return;
    this.phase = { type: "blocked" };
  }
}
