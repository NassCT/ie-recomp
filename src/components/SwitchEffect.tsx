// The short coloured fade played over the page when another version is chosen (lib/switchEffect.ts).
import { useEffect, useRef, useState } from "react";
import type { Edition } from "../lib/cartridges";
import { playSwitch } from "../lib/switchEffect";

export function SwitchEffect({ edition, onEnd }: { edition: Edition; onEnd: () => void }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  // The card cannot draw it: a plain fade in the same colours (styles/switch.css).
  const [plain, setPlain] = useState(false);
  const end = useRef(onEnd);
  end.current = onEnd;
  useEffect(() => {
    if (plain || !canvas.current) return;
    const stop = playSwitch(canvas.current, edition, () => end.current());
    if (!stop) setPlain(true);
    return () => stop?.();
  }, [edition, plain]);
  return plain ? <div className={`switch-fx plain fx-${edition}`} aria-hidden="true" onAnimationEnd={onEnd} />
    : <canvas ref={canvas} className="switch-fx" aria-hidden="true" />;
}
