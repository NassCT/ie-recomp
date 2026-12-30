// Pointer identity and zoom maths for the wiki's single-player 3D viewer.
// A second finger changes the gesture, not the first finger's rotation origin.
export const MIN_FIGURE_ZOOM = 0.75;
export const MAX_FIGURE_ZOOM = 1.6;
export const FIGURE_ZOOM_STEP = 0.25;

export const clampFigureZoom = (value: number): number => Number.isFinite(value)
  ? Math.max(MIN_FIGURE_ZOOM, Math.min(MAX_FIGURE_ZOOM, value)) : 1;

/** A set of team kits stays side by side; magnification is for one figure only. */
export const figureZoomForCount = (value: number, count: number): number => count === 1 ? clampFigureZoom(value) : 1;

interface Point { x: number; y: number; type: string }
interface Change { turn: number; zoom?: number }
const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
const valid = (x: number, y: number) => Number.isFinite(x) && Number.isFinite(y);

export class FigureGesture {
  private points = new Map<number, Point>();
  private pinch: { distance: number; zoom: number } | null = null;

  private readonly zoomable: boolean;

  constructor(zoomable: boolean) { this.zoomable = zoomable; }

  get active() { return this.points.size > 0; }

  start(id: number, x: number, y: number, type: string, zoom: number): boolean {
    if (!valid(x, y) || this.points.has(id) || this.points.size >= 2) return false;
    if (this.points.size && (!this.zoomable || type !== "touch" || this.points.values().next().value?.type !== "touch")) return false;
    this.points.set(id, { x, y, type });
    if (this.points.size === 2) {
      const [a, b] = Array.from(this.points.values());
      this.pinch = { distance: distance(a, b), zoom: clampFigureZoom(zoom) };
    }
    return true;
  }

  move(id: number, x: number, y: number): Change | null {
    const old = this.points.get(id);
    if (!old || !valid(x, y)) return null;
    this.points.set(id, { x, y, type: old.type });
    if (this.pinch) {
      const [a, b] = Array.from(this.points.values()), span = distance(a, b);
      // Coincident touches have no useful scale until they move apart.
      if (this.pinch.distance < 1) {
        if (span >= 1) this.pinch.distance = span;
        return { turn: 0 };
      }
      return { turn: 0, zoom: clampFigureZoom(this.pinch.zoom * span / this.pinch.distance) };
    }
    return { turn: (x - old.x) / 90 };
  }

  end(id: number) {
    if (this.points.delete(id)) this.pinch = null;
  }

  clear() { this.points.clear(); this.pinch = null; }
}
