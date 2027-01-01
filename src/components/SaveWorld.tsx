// What the save editor shows of the game, with the pieces of the wiki: the faces, the picture and the
// scene of a technique, the players in 3D. It is read from the cartridge when a tab needs it; until
// then, and where it cannot be read, the editor keeps its names alone.
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { World, WorldMove } from "../data/types";
import { facesOf } from "../lib/faces";
import { foldQuery } from "../lib/virtualList";
import { indexWorld, itemPicture, manualSigns } from "../lib/wiki";
import { loadWorld } from "../lib/world";
import { MoveStill } from "../pages/wiki/MoveTile";
import { PlayerFigure } from "../pages/wiki/PlayersTab";
import { Wiki, useWiki, type WikiContext } from "../pages/wiki/context";
import { MoveScene } from "../pages/wiki/parts";
import { Face, KindIcon, ManualSigns } from "./game";

const Ready = createContext(false);
const nothing = () => {};
const none: ReadonlySet<number> = new Set();

/** The game of the save, once `wanted`. */
export function useSaveWorld(edition: string | null, wanted: boolean): WikiContext | null {
  const { i18n } = useTranslation();
  const [world, setWorld] = useState<World | null>(null);
  useEffect(() => {
    if (!wanted || !edition) return;
    let alive = true;
    facesOf(edition);
    loadWorld(edition, i18n.language).then((w) => { if (alive) setWorld(w); }).catch((e) => console.error("Could not read the game for the save editor", e));
    return () => { alive = false; };
  }, [edition, wanted, i18n.language]);
  return useMemo(() => world && edition ? {
    version: edition, world, index: indexWorld(world, { money: "", friendship: "" }), favorites: none, toggleFavorite: nothing, marked: none, toggleMarked: nothing,
    at: { tab: "moves" }, go: nothing, pick: nothing, jump: 0, nameOf: String, regionOf: () => "", itemName: String, kept: new Map(), others: [],
  } : null, [world, edition]);
}

export function SaveWorld({ game, children }: { game: WikiContext | null; children: ReactNode }) {
  const signs = useMemo(() => (game ? manualSigns(game.world) : {}), [game]);
  return <Ready.Provider value={!!game}><Wiki.Provider value={game}><ManualSigns.Provider value={signs}>{children}</ManualSigns.Provider></Wiki.Provider></Ready.Provider>;
}

/** The game's record of a technique of a save: a second copy that the wiki leaves out is the one of the same name. */
export function moveFinder(game: WikiContext | null): (id: number, name?: string, kind?: string) => WorldMove | undefined {
  if (!game) return () => undefined;
  const like = new Map(game.world.techniques.map((m) => [`${m.kind}\n${foldQuery(m.name)}`, m]));
  return (id, name = "", kind = "") => game.index.moves.get(id) ?? like.get(`${kind}\n${foldQuery(name)}`);
}

/** A player's face, once the game is read. */
export function SaveFace({ uid }: { uid: number }) {
  const game = useWiki() as WikiContext | null;
  return game && <Face uid={uid} element={game.index.players.get(uid)?.element} />;
}

/** An object's picture, where the game has one. */
export function SaveItem({ id }: { id: number }) {
  const game = useWiki() as WikiContext | null, picture = game && itemPicture(game.world, id);
  return picture ? <img className="wk-item-art" src={picture} alt="" draggable={false} /> : null;
}

/** The picture of a technique, or the sign of its kind. */
export function MovePicture({ move, kind }: { move?: WorldMove; kind?: string }) {
  return useContext(Ready) && move ? <MoveStill move={move} /> : <span className="mvt-still"><KindIcon kind={kind} /></span>;
}

/** The technique on its scene, done by this player when he plays in a team of the game; the player himself without one. */
export function SaveStage({ uid, move, player: shown }: { uid: number; move?: WorldMove; player: boolean }) {
  const game = useWiki() as WikiContext | null, player = game?.index.players.get(uid);
  if (!game) return null;
  const figure = player && <PlayerFigure key={uid} player={player} teams={game.index.teams.get(uid) ?? []} />;
  return <div className={`se-stage${shown ? " chosen" : ""}`}>{move && !shown
    ? <MoveScene key={`${uid}:${move.id}`} move={move} learners={[uid, ...(game.index.learners.get(move.id) ?? []).map((l) => l.player.uid)]} without={figure} />
    : figure}</div>;
}
