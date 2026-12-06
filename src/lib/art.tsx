import type React from "react";
import { useEffect, useState, type CSSProperties } from "react";
import type { ArtId } from "../data/types";

// The illustrations come from the player's cartridge: the launcher extracts them at first
// launch (roadmap 2.3.e-4). In development, some can be put in public/art/ (ignored by Git).
// Without an image, a neutral gradient shows.
const tints: Record<string, [string, string]> = {
  a02: ["#1b2f6e", "#3a7bd5"], a04: ["#2b1d5e", "#7a4fd0"], a05: ["#0d3a6e", "#2fb0e0"], a12: ["#5a2a0e", "#e08a2a"],
  a13: ["#123c54", "#3aa0b0"], a16: ["#3a2a12", "#c0903a"], a18: ["#14453a", "#4fc08a"], a25: ["#1c2a5a", "#e06a3a"],
};

// Loading state of each image, shared by all components.
const status = new Map<ArtId, "ok" | "missing">();
const waiting = new Map<ArtId, Set<() => void>>();

function load(id: ArtId) {
  if (status.has(id) || waiting.has(id)) return;
  waiting.set(id, new Set());
  const img = new Image();
  const done = (s: "ok" | "missing") => { status.set(id, s); waiting.get(id)!.forEach((f) => f()); waiting.delete(id); };
  img.onload = () => done("ok");
  img.onerror = () => done("missing");
  img.src = `/art/${id}.png`;
}

/** Background style of an illustration: the image if it exists, otherwise a neutral gradient. */
export function useArt(id: ArtId): CSSProperties {
  const [, refresh] = useState(0);
  useEffect(() => {
    load(id);
    const cb = () => refresh((n) => n + 1);
    waiting.get(id)?.add(cb);
    return () => { waiting.get(id)?.delete(cb); };
  }, [id]);
  if (status.get(id) === "ok") return { backgroundImage: `url(/art/${id}.png)`, backgroundColor: "#0a1430" };
  const [a, b] = tints[id] ?? ["#14306e", "#2a7bd5"];
  return { backgroundImage: `linear-gradient(135deg, ${a}, ${b})` };
}

/** A block that shows an illustration. */
export function Art({ id, className = "", children, ...rest }: { id: ArtId; className?: string; children?: React.ReactNode } & React.HTMLAttributes<HTMLElement>) {
  const style = useArt(id);
  return <i className={`art ${className}`} style={style} {...rest}>{children}</i>;
}
