// The scene of a special technique, played in 3D when one asks for it. Nothing runs before nor after.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { WorldMove } from "../data/types";
import { worldScene } from "../data/source";
import { PlayIcon } from "../icons/Icon";
import { readScene, theatre, type Scene } from "../lib/scene";

export function Theatre({ version, move, ours, theirs }: { version: string; move: WorldMove; ours: number[][]; theirs: number[][] }) {
  const { t } = useTranslation();
  const place = useRef<HTMLDivElement>(null);
  const [scene, setScene] = useState<Scene | null>(null), [on, setOn] = useState(true), [broken, setBroken] = useState(false);
  useEffect(() => {
    let alive = true;
    // Going through the list fast reads only the technique one stops at.
    const wait = setTimeout(() => {
      worldScene(move.id, ours, theirs, version).then((b) => { if (alive && b.byteLength) setScene(readScene(b)); }, () => { /* a scene that cannot be read is not shown */ });
    }, 200);
    return () => { alive = false; clearTimeout(wait); };
  }, [move, ours, theirs, version]);
  const played = useRef<{ play: () => void } | null>(null);
  useEffect(() => {
    const at = place.current;
    if (!scene || !at) return;
    const canvas = document.createElement("canvas");
    at.prepend(canvas);
    const s = theatre(canvas);
    if (!s) { canvas.remove(); setBroken(true); return; }
    s.show(scene);
    let frame = 0, start = 0, now = 0;
    // A third of the way in, a still picture already says what the technique is.
    const still = scene.seconds / 3;
    const step = (time: number) => {
      start ||= time;
      now = (time - start) / 1000;
      if (now < scene.seconds) { s.draw(now); frame = requestAnimationFrame(step); } else { now = still; s.draw(now); setOn(false); }
    };
    const play = () => { cancelAnimationFrame(frame); start = 0; setOn(true); frame = requestAnimationFrame(step); };
    played.current = { play };
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) { now = still; setOn(false); } else play();
    const watch = new ResizeObserver(() => s.draw(now));
    watch.observe(canvas);
    const lost = () => { cancelAnimationFrame(frame); setBroken(true); };
    canvas.addEventListener("webglcontextlost", lost);
    return () => { cancelAnimationFrame(frame); watch.disconnect(); canvas.removeEventListener("webglcontextlost", lost); played.current = null; s.end(); canvas.remove(); };
  }, [scene]);
  if (!scene || broken) return null;
  return (
    <div className={on ? "theatre on" : "theatre"} ref={place}>
      <button type="button" aria-label={t("wiki.watch", { move: move.name })} onClick={() => played.current?.play()}><PlayIcon /></button>
    </div>
  );
}
