// Players in 3D, side by side: they turn together, with the mouse, the arrows or a controller.
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { stage, type Figure } from "../lib/figure";
import { motionReduced } from "../lib/accessibility";

/** The models stand turned to their side; this one shows them almost from the front. */
const FRONT = -Math.PI / 2 - 0.35;
const STEP = Math.PI / 12;
/** The graphics card may drop a drawing: it is made again, but not for ever. */
const TRIES = 4;

export function Figures({ figures, labels, title }: { figures: Figure[]; labels: string[]; title: string }) {
  const { t } = useTranslation();
  const place = useRef<HTMLDivElement>(null), on = useRef<ReturnType<typeof stage>>(null);
  const angle = useRef(FRONT), held = useRef<number | null>(null);
  const [tries, setTries] = useState(0);
  const draw = () => {
    try { on.current?.draw(angle.current); } catch { setTries(TRIES); return; }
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
    // They come with one turn, then stay still.
    let frame = 0;
    const start = performance.now(), long = motionReduced() ? 0 : 900;
    const come = (now: number) => {
      if (held.current !== null) return;
      const left = long && !motionReduced() ? Math.min(1, Math.max(0, 1 - (now - start) / long)) : 0;
      angle.current = FRONT - Math.PI * 2 * left ** 3;
      draw();
      if (left > 0) frame = requestAnimationFrame(come);
    };
    frame = requestAnimationFrame(come);
    const watch = new ResizeObserver(draw);
    watch.observe(canvas);
    return () => { cancelAnimationFrame(frame); watch.disconnect(); canvas.removeEventListener("webglcontextlost", lost); on.current = null; s.end(); canvas.remove(); };
  }, [figures, tries]);
  const turn = (by: number) => { angle.current += by; draw(); };
  const move = (e: PointerEvent) => { if (held.current === null) return; turn((e.clientX - held.current) / 90); held.current = e.clientX; };
  const drop = () => { held.current = null; };
  const keys = (e: KeyboardEvent) => {
    const by = e.key === "ArrowLeft" ? -STEP : e.key === "ArrowRight" ? STEP : 0;
    if (by) { e.preventDefault(); e.stopPropagation(); turn(by); }
  };
  if (tries >= TRIES) return <p className="note">{t("wiki.no3d")}</p>;
  return (
    <div className="figures">
      <div className="figures-stage" ref={place} role="slider" aria-label={title} aria-valuemin={0} aria-valuemax={360} aria-valuenow={0} tabIndex={0} onKeyDown={keys}
        onPointerDown={(e) => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); held.current = e.clientX; } }} onPointerMove={move} onPointerUp={drop} onPointerCancel={drop} />
      <div className="figure-names">{labels.map((l, i) => <span key={i}>{l}</span>)}</div>
    </div>
  );
}
