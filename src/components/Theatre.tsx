// The scene of a special technique, played once and replayable when asked.
// Its absence or an unreadable scene is shown explicitly rather than hiding the panel.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { WorldMove } from "../data/types";
import { worldScene } from "../data/source";
import { PlayIcon } from "../icons/Icon";
import { motionReduced } from "../lib/accessibility";
import { readScene, theatre, type Scene } from "../lib/scene";
import { stillOf } from "../lib/stills";

type SceneRead = { status: "loading" | "missing" | "error" } | { status: "ready"; scene: Scene };

export function Theatre({ version, move, ours, theirs }: { version: string; move: WorldMove; ours: number[][]; theirs: number[][] }) {
  const { t } = useTranslation();
  const place = useRef<HTMLDivElement>(null);
  const [read, setRead] = useState<SceneRead>({ status: "loading" });
  const scene = read.status === "ready" ? read.scene : null;
  const [on, setOn] = useState(false), [broken, setBroken] = useState(false);
  useEffect(() => {
    let alive = true;
    setRead({ status: "loading" });
    setBroken(false);
    // Going through the list fast reads only the technique one stops at.
    const wait = setTimeout(() => {
      worldScene(move.id, ours, theirs, version).then((b) => {
        if (!alive) return;
        setRead(b.byteLength ? { status: "ready", scene: readScene(b) } : { status: "missing" });
      }).catch(() => { if (alive) setRead({ status: "error" }); });
    }, 200);
    return () => { alive = false; clearTimeout(wait); };
  }, [move, ours, theirs, version]);
  const played = useRef<{ play: () => void } | null>(null);
  useEffect(() => {
    const at = place.current;
    if (!scene || !at || broken) return;
    const canvas = document.createElement("canvas");
    at.prepend(canvas);
    const s = theatre(canvas);
    if (!s) { canvas.remove(); setBroken(true); return; }
    try { s.show(scene); } catch { s.end(); canvas.remove(); setBroken(true); return; }
    let frame = 0, start = 0, now = 0, manual = false, failed = false;
    // At rest, the moment its picture in the list shows, or a third of the way in.
    const still = () => stillOf(version, move.id)?.seconds ?? scene.seconds / 3;
    const draw = (seconds: number) => {
      if (failed) return false;
      try { s.draw(seconds); return true; }
      catch { failed = true; cancelAnimationFrame(frame); setBroken(true); return false; }
    };
    const stop = () => { now = still(); draw(now); setOn(false); };
    const step = (time: number) => {
      start ||= time;
      now = (time - start) / 1000;
      if ((!manual && motionReduced()) || now >= scene.seconds) { stop(); return; }
      if (draw(now)) frame = requestAnimationFrame(step);
    };
    const play = (asked: boolean) => { cancelAnimationFrame(frame); manual = asked; start = 0; setOn(true); frame = requestAnimationFrame(step); };
    played.current = { play: () => play(true) };
    // Reduce motion is the launcher's setting as well as that of the operating system.
    if (motionReduced()) stop(); else play(false);
    const watch = new ResizeObserver(() => draw(now));
    watch.observe(canvas);
    const lost = () => { failed = true; cancelAnimationFrame(frame); setBroken(true); };
    canvas.addEventListener("webglcontextlost", lost);
    return () => { cancelAnimationFrame(frame); watch.disconnect(); canvas.removeEventListener("webglcontextlost", lost); played.current = null; s.end(); canvas.remove(); };
  }, [scene, broken, version, move]);
  if (broken) return <p className="note" role="status">{t("wiki.no3d")}</p>;
  if (read.status !== "ready") return <p className="note" role="status">{t(read.status === "loading" ? "editor.loading" : read.status === "missing" ? "wiki.noTechnique3d" : "wiki.technique3dFailed")}</p>;
  return (
    <div className={`theatre${scene?.wide ? " wide" : ""}${on ? " on" : ""}`} ref={place}>
      <button type="button" aria-label={t("wiki.watch", { move: move.name })} onClick={() => played.current?.play()}><PlayIcon /></button>
    </div>
  );
}
