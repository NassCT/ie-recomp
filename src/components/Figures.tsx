// Players in 3D, side by side: they turn together, with the mouse, the arrows or a controller's sticks.
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { stage, type Figure } from "../lib/figure";

/** The models stand turned to their side; this one shows them almost from the front. */
const FRONT = -Math.PI / 2 - 0.35;
const STEP = Math.PI / 12;

/** Given a `key` of its own for each set of figures: a canvas is drawn on by one stage. */
export function Figures({ figures, labels, title, without }: { figures: Figure[]; labels: string[]; title: string; without: ReactNode }) {
  const canvas = useRef<HTMLCanvasElement>(null), on = useRef<ReturnType<typeof stage>>(null);
  const angle = useRef(FRONT), held = useRef<number | null>(null);
  const [none, setNone] = useState(false);
  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const s = stage(c);
    if (!s) { setNone(true); return; }
    on.current = s;
    s.show(figures);
    // They come with one turn, then stay still.
    let frame = 0;
    const start = performance.now(), long = matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 900;
    const come = (now: number) => {
      const left = long ? Math.max(0, 1 - (now - start) / long) : 0;
      if (held.current === null) { angle.current = FRONT - Math.PI * 2 * left ** 3; s.draw(angle.current); }
      if (left > 0 && held.current === null) frame = requestAnimationFrame(come);
    };
    frame = requestAnimationFrame(come);
    const watch = new ResizeObserver(() => s.draw(angle.current));
    watch.observe(c);
    return () => { cancelAnimationFrame(frame); watch.disconnect(); on.current = null; s.end(); };
  }, [figures]);
  const turn = (by: number) => { angle.current += by; on.current?.draw(angle.current); };
  const move = (e: PointerEvent) => { if (held.current === null) return; turn((e.clientX - held.current) / 90); held.current = e.clientX; };
  const keys = (e: KeyboardEvent) => {
    const by = e.key === "ArrowLeft" ? -STEP : e.key === "ArrowRight" ? STEP : 0;
    if (by) { e.preventDefault(); e.stopPropagation(); turn(by); }
  };
  if (none) return <>{without}</>;
  return (
    <div className="figures" role="img" aria-label={title} tabIndex={0} onKeyDown={keys}
      onPointerDown={(e) => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); held.current = e.clientX; } }} onPointerMove={move} onPointerUp={() => { held.current = null; }} onPointerCancel={() => { held.current = null; }}>
      <canvas ref={canvas} />
      <div className="figure-names">{labels.map((l, i) => <span key={i}>{l}</span>)}</div>
    </div>
  );
}
