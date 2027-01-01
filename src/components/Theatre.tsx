// The scene of a special technique, with what a player needs: play, pause, any moment of it, and its sound.
// Its absence or an unreadable scene is shown explicitly rather than hiding the panel.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { WorldMove } from "../data/types";
import { worldScene, worldSceneSound } from "../data/source";
import { LineIcon, PlayIcon } from "../icons/Icon";
import { motionReduced } from "../lib/accessibility";
import { readScene, theatre, type Scene } from "../lib/scene";
import { heardBefore, keepHeard, sceneSound } from "../lib/sceneSound";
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
  const played = useRef<{ toggle: () => void; go: (seconds: number) => void; hear: () => void } | null>(null);
  const line = useRef<HTMLInputElement>(null);
  const [loud, setLoud] = useState(heardBefore), heard = useRef(loud);
  useEffect(() => {
    const at = place.current;
    if (!scene || !at || broken) return;
    const canvas = document.createElement("canvas");
    at.prepend(canvas);
    const s = theatre(canvas);
    if (!s) { canvas.remove(); setBroken(true); return; }
    try { s.show(scene); } catch { s.end(); canvas.remove(); setBroken(true); return; }
    let frame = 0, start = 0, now = 0, manual = false, failed = false;
    const sound = sceneSound(() => worldSceneSound(move.id, version));
    // At rest, the moment its picture in the list shows, or a third of the way in.
    const still = () => stillOf(version, move.id)?.seconds ?? scene.seconds / 3;
    const draw = (seconds: number) => {
      if (failed) return false;
      if (line.current) line.current.value = String(seconds);
      try { s.draw(seconds); return true; }
      catch { failed = true; cancelAnimationFrame(frame); sound.stop(); setBroken(true); return false; }
    };
    const rest = (seconds: number) => { cancelAnimationFrame(frame); frame = 0; now = seconds; draw(now); setOn(false); };
    // Played again, it starts from its beginning.
    const over = () => { now = 0; if (line.current) line.current.value = "0"; };
    // At its end the sound may still ring.
    const step = (time: number) => {
      start ||= time - now * 1000;
      now = (time - start) / 1000;
      if (!manual && motionReduced()) { sound.stop(); return rest(still()); }
      if (now >= scene.seconds) { rest(still()); over(); return; }
      if (draw(now)) frame = requestAnimationFrame(step);
    };
    const play = (asked: boolean) => { cancelAnimationFrame(frame); manual = asked; start = 0; setOn(true); frame = requestAnimationFrame(step); if (heard.current) sound.play(now); };
    const pause = () => { sound.stop(); rest(now); };
    played.current = {
      toggle: () => (frame ? pause() : play(true)),
      go: (seconds) => { const going = frame !== 0; pause(); now = Math.min(seconds, scene.seconds); draw(now); if (going) play(true); },
      hear: () => { if (heard.current && frame) sound.play(now); else sound.stop(); },
    };
    // Reduce motion is the launcher's setting as well as that of the operating system.
    // Read while one is elsewhere, it waits.
    if (motionReduced() || document.hidden || !document.hasFocus()) { rest(still()); over(); } else play(false);
    // Nothing goes on behind another window or a game.
    const away = () => { if (frame) pause(); else sound.stop(); };
    window.addEventListener("blur", away);
    document.addEventListener("visibilitychange", away);
    const watch = new ResizeObserver(() => draw(now));
    watch.observe(canvas);
    const lost = () => { failed = true; cancelAnimationFrame(frame); sound.stop(); setBroken(true); };
    canvas.addEventListener("webglcontextlost", lost);
    return () => { cancelAnimationFrame(frame); sound.end(); window.removeEventListener("blur", away); document.removeEventListener("visibilitychange", away); watch.disconnect(); canvas.removeEventListener("webglcontextlost", lost); played.current = null; s.end(); canvas.remove(); };
  }, [scene, broken, version, move]);
  if (broken) return <p className="note" role="status">{t("wiki.no3d")}</p>;
  if (read.status !== "ready") return <p className="note" role="status">{t(read.status === "loading" ? "editor.loading" : read.status === "missing" ? "wiki.noTechnique3d" : "wiki.technique3dFailed")}</p>;
  return (
    <div className="theatre-player">
      <div className={`theatre${scene?.wide ? " wide" : ""}${on ? " on" : ""}`} ref={place}>
        <button type="button" tabIndex={-1} aria-label={t("wiki.watch", { move: move.name })} onClick={() => played.current?.toggle()}><PlayIcon /></button>
      </div>
      <div className="theatre-bar">
        <button type="button" title={t(on ? "music.pause" : "music.play")} aria-label={t(on ? "music.pause" : "music.play")} onClick={() => played.current?.toggle()}><LineIcon name={on ? "pause" : "play"} /></button>
        <input ref={line} type="range" min={0} max={scene?.seconds} step={0.05} defaultValue={0} aria-label={t("wiki.sceneMoment")} onInput={(e) => played.current?.go(Number(e.currentTarget.value))} />
        <button type="button" className={loud ? "on" : undefined} aria-pressed={loud} title={t("wiki.sceneSound")} aria-label={t("wiki.sceneSound")} onClick={() => { heard.current = !loud; setLoud(!loud); keepHeard(!loud); played.current?.hear(); }}><LineIcon name="volume" /></button>
      </div>
    </div>
  );
}
