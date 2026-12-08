import type React from "react";
import { useEffect, useState, type CSSProperties } from "react";
import type { ArtId } from "../data/types";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./backend";

// The illustrations come from the player's cartridge: the launcher reads them when it prepares
// the game (src-tauri/src/art.rs), into its local folder, and shows them through the asset
// protocol. In the browser (development), some can be put in public/art/ (ignored by Git).
// Without an image, a neutral gradient shows.
const tints: Record<string, [string, string]> = {
  a02: ["#1b2f6e", "#3a7bd5"], a04: ["#2b1d5e", "#7a4fd0"], a05: ["#0d3a6e", "#2fb0e0"], a12: ["#5a2a0e", "#e08a2a"],
  a13: ["#123c54", "#3aa0b0"], a16: ["#3a2a12", "#c0903a"], a18: ["#14453a", "#4fc08a"], a25: ["#1c2a5a", "#e06a3a"],
};

// Loading state of each image, shared by all components.
const status = new Map<ArtId, "ok" | "missing">();
const waiting = new Map<ArtId, Set<() => void>>();
// Every mounted illustration, to show the pictures once they are read from the cartridge.
const mounted = new Set<() => void>();

// Where the pictures are: the art folder (Tauri), or public/art/ in the browser.
let base: string | null = inTauri ? null : "/art";
const url = (id: ArtId) => (base === "/art" ? `/art/${id}.png` : convertFileSrc(`${base}/${id}.png`));

function locate() {
  invoke<string | null>("art_dir").then((dir) => {
    // Another version: its own pictures (none yet until its cartridge is given).
    if (dir === base) return;
    base = dir;
    status.clear();
    mounted.forEach((f) => f());
  }).catch(() => {});
}
/** The version changed (cartridge.rs): its pictures. */
export function reloadArt() {
  if (inTauri) locate();
}

if (inTauri) {
  locate();
  // Read in the background at startup, or when the game is prepared.
  void listen("art-ready", locate);
  void listen("prepare-done", locate);
}

function load(id: ArtId) {
  if (!base || status.has(id) || waiting.has(id)) return;
  waiting.set(id, new Set());
  const img = new Image();
  const done = (s: "ok" | "missing") => { status.set(id, s); waiting.get(id)!.forEach((f) => f()); waiting.delete(id); };
  img.onload = () => done("ok");
  img.onerror = () => done("missing");
  img.src = url(id);
}

/** Background style of an illustration: the image if it exists, otherwise a neutral gradient. */
export function useArt(id: ArtId): CSSProperties {
  const [, refresh] = useState(0);
  useEffect(() => {
    const cb = () => refresh((n) => n + 1);
    const again = () => { load(id); waiting.get(id)?.add(cb); cb(); };
    mounted.add(again);
    load(id);
    waiting.get(id)?.add(cb);
    return () => { mounted.delete(again); waiting.get(id)?.delete(cb); };
  }, [id]);
  if (status.get(id) === "ok") return { backgroundImage: `url("${url(id)}")`, backgroundColor: "#0a1430" };
  const [a, b] = tints[id] ?? ["#14306e", "#2a7bd5"];
  return { backgroundImage: `linear-gradient(135deg, ${a}, ${b})` };
}

/** A block that shows an illustration. */
export function Art({ id, className = "", children, ...rest }: { id: ArtId; className?: string; children?: React.ReactNode } & React.HTMLAttributes<HTMLElement>) {
  const style = useArt(id);
  return <i className={`art ${className}`} style={style} {...rest}>{children}</i>;
}
