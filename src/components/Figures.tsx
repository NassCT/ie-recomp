// Players in 3D, side by side, doing a movement of the game: they turn together, with the mouse, the arrows or a controller.
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { stage, type Figure } from "../lib/figure";
import { motionReduced } from "../lib/accessibility";
import { clampFigureZoom, FIGURE_ZOOM_STEP, FigureGesture, MAX_FIGURE_ZOOM, MIN_FIGURE_ZOOM } from "../lib/figureGesture";

/** Their movements are made facing us; seen a little from the side. */
const FRONT = 0.5;
const STEP = Math.PI / 12;
/** The graphics card may drop a drawing: it is made again, but not for ever. */
const TRIES = 4;
/** The games show 30 pictures a second; waiting, a slow movement, is as smooth with 20. */
const tick = (motion = 0) => 1000 / (motion ? 30 : 20) - 4;
/** Nobody at the mouse, the keys or the controller for this long: the player stops too, and the launcher rests. */
const REST = 30_000;

export function Figures({ figures, labels, title, zoomable = false, motion }: { figures: Figure[]; labels: string[]; title: string; zoomable?: boolean; /** the movement asked for; else they wait, or stay still with less motion */ motion?: number }) {
  const { t } = useTranslation();
  const canZoom = zoomable && figures.length === 1;
  const place = useRef<HTMLDivElement>(null), on = useRef<ReturnType<typeof stage>>(null);
  const angle = useRef(FRONT), zoom = useRef(1), interacted = useRef(false);
  const doing = useRef({ motion, since: 0 }), now = useRef(0);
  const gesture = useRef(new FigureGesture(canZoom));
  const [tries, setTries] = useState(0);
  const [zoomPercent, setZoomPercent] = useState(100);
  const resume = useRef(() => {});
  const draw = () => {
    try { on.current?.draw(angle.current, zoom.current, doing.current.motion, now.current); } catch { setTries(TRIES); return; }
    const degrees = Math.round(((angle.current - FRONT) * 180) / Math.PI) % 360;
    place.current?.setAttribute("aria-valuenow", String((degrees + 360) % 360));
  };
  useEffect(() => {
    const at = place.current;
    if (!at || tries >= TRIES) return;
    // A canvas of its own each time: one that was let go cannot be drawn on again.
    const canvas = document.createElement("canvas");
    at.append(canvas);
    const s = stage(canvas);
    if (!s) { canvas.remove(); setTries(TRIES); return; }
    on.current = s;
    try { s.show(figures); } catch { on.current = null; s.end(); canvas.remove(); setTries(TRIES); return; }
    const lost = () => setTries((n) => n + 1);
    canvas.addEventListener("webglcontextlost", lost);
    // They come with one turn, then go on with their movement, as long as the window is used.
    let frame = 0, last = 0, used = performance.now();
    const start = performance.now(), long = motionReduced() ? 0 : 900;
    const step = (time: number) => {
      const still = motionReduced() && doing.current.motion === undefined, left = long && !still ? Math.max(0, 1 - Math.max(0, time - start) / long) : 0;
      if (time - last >= tick(left > 0 ? 1 : doing.current.motion)) {
        last = time;
        doing.current.since ||= time;
        now.current = still ? 0 : (time - doing.current.since) / 1000;
        if (!interacted.current) angle.current = FRONT - Math.PI * 2 * left ** 3;
        draw();
      }
      frame = (still || !document.hasFocus() || time - used > REST) && left <= 0 ? 0 : requestAnimationFrame(step);
    };
    const go = () => { used = performance.now(); if (!frame) frame = requestAnimationFrame(step); };
    resume.current = go;
    go();
    const wakes = ["focus", "pointermove", "keydown", "focusin"];
    wakes.forEach((w) => window.addEventListener(w, go));
    const watch = new ResizeObserver(draw);
    watch.observe(canvas);
    return () => { cancelAnimationFrame(frame); wakes.forEach((w) => window.removeEventListener(w, go)); resume.current = () => {}; watch.disconnect(); canvas.removeEventListener("webglcontextlost", lost); gesture.current.clear(); on.current = null; s.end(); canvas.remove(); };
  }, [figures, tries]);
  useEffect(() => { doing.current = { motion, since: 0 }; resume.current(); }, [motion]);
  const turn = (by: number) => { interacted.current = true; angle.current += by; draw(); };
  const magnify = (value: number) => {
    if (!canZoom) return;
    interacted.current = true;
    const next = clampFigureZoom(value);
    if (zoom.current === next) return;
    zoom.current = next; setZoomPercent(Math.round(next * 100)); draw();
  };
  const start = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || !gesture.current.start(e.pointerId, e.clientX, e.clientY, e.pointerType, zoom.current)) return;
    interacted.current = true;
    try { e.currentTarget.setPointerCapture(e.pointerId); } catch { gesture.current.end(e.pointerId); }
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const change = gesture.current.move(e.pointerId, e.clientX, e.clientY);
    if (!change) return;
    if (change.turn) turn(change.turn);
    if (change.zoom !== undefined) magnify(change.zoom);
  };
  const drop = (e: PointerEvent<HTMLDivElement>) => gesture.current.end(e.pointerId);
  const keys = (e: KeyboardEvent) => {
    const by = e.key === "ArrowLeft" ? -STEP : e.key === "ArrowRight" ? STEP : 0;
    if (by) { e.preventDefault(); e.stopPropagation(); turn(by); return; }
    if (!canZoom) return;
    const next = e.key === "+" || e.key === "=" ? zoom.current + FIGURE_ZOOM_STEP : e.key === "-" || e.key === "_" ? zoom.current - FIGURE_ZOOM_STEP : e.key === "Home" ? 1 : undefined;
    if (next !== undefined) { e.preventDefault(); e.stopPropagation(); magnify(next); }
  };
  if (tries >= TRIES) return <p className="note">{t("wiki.no3d")}</p>;
  return (
    <div className="figures">
      <div className={`figures-stage${canZoom ? " figure-zoomable" : ""}`} ref={place} role="slider" aria-label={title} aria-valuemin={0} aria-valuemax={360} aria-valuenow={0} tabIndex={0} onKeyDown={keys}
        onPointerDown={start} onPointerMove={move} onPointerUp={drop} onPointerCancel={drop} onLostPointerCapture={drop} />
      <div className="figure-names">{labels.map((l, i) => <span key={i}>{l}</span>)}</div>
      {canZoom && <div className="figures-tools" role="group" aria-label={t("settings.cameraZoom.name")}>
        <button type="button" className="sk sm" title={t("gallery.zoomOut")} aria-label={t("gallery.zoomOut")} disabled={zoomPercent <= MIN_FIGURE_ZOOM * 100} onClick={() => magnify(zoom.current - FIGURE_ZOOM_STEP)}>−</button>
        <button type="button" className="sk sm figures-zoom-value" title={t("gallery.zoomFit")} aria-label={`${t("gallery.zoomFit")} (${zoomPercent} %)`} onClick={() => magnify(1)}>{zoomPercent} %</button>
        <button type="button" className="sk sm" title={t("gallery.zoomIn")} aria-label={t("gallery.zoomIn")} disabled={zoomPercent >= MAX_FIGURE_ZOOM * 100} onClick={() => magnify(zoom.current + FIGURE_ZOOM_STEP)}>+</button>
      </div>}
    </div>
  );
}
