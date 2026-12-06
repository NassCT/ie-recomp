import type React from "react";
import { useEffect, useState, type CSSProperties } from "react";
import type { ArtId } from "../data/types";

// Les illustrations viennent de la cartouche du joueur : le launcher les extrait au
// premier lancement (feuille de route 2.3.e-4). En développement, on peut en déposer
// dans public/art/ (ignoré par Git). Sans image, un dégradé neutre s'affiche.
const tints: Record<string, [string, string]> = {
  a02: ["#1b2f6e", "#3a7bd5"], a04: ["#2b1d5e", "#7a4fd0"], a05: ["#0d3a6e", "#2fb0e0"], a12: ["#5a2a0e", "#e08a2a"],
  a13: ["#123c54", "#3aa0b0"], a16: ["#3a2a12", "#c0903a"], a18: ["#14453a", "#4fc08a"], a25: ["#1c2a5a", "#e06a3a"],
};

// État de chargement de chaque image, partagé par tous les composants.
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

/** Style de fond d'une illustration : l'image si elle existe, sinon un dégradé neutre. */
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

/** Un bloc qui affiche une illustration. */
export function Art({ id, className = "", children, ...rest }: { id: ArtId; className?: string; children?: React.ReactNode } & React.HTMLAttributes<HTMLElement>) {
  const style = useArt(id);
  return <i className={`art ${className}`} style={style} {...rest}>{children}</i>;
}
