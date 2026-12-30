import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { SideMenu } from "../components/SideMenu";
import { Empty, PageTitle, Sk } from "../components/ui";
import type { FilledName } from "../icons/Icon";
import type { Game, World } from "../data/types";
import { errorText } from "../lib/errors";
import { facesOf } from "../lib/faces";
import { usePageKeys } from "../lib/nav";
import { indexWorld, placeName } from "../lib/wiki";
import { loadWorld } from "../lib/world";
import { favoritePlayers, readNotebook, saveNotebook, toggleNotebook, markedRecruits, readRecruitMarks, saveRecruitMarks, toggleRecruitMark } from "../lib/recruitNotebook";
import { rememberWikiFrame, restoreWikiFrame, revealWikiTarget, type WikiFrame } from "../lib/wikiNav";
import type { EditorTarget } from "./editor/context";
import { Wiki as Context, type WikiContext, type WikiTab, type WikiTarget } from "./wiki/context";
import { ItemsTab } from "./wiki/ItemsTab";
import { MapTab } from "./wiki/MapTab";
import { MovesTab } from "./wiki/MovesTab";
import { forgetMaps } from "./wiki/parts";
import { PlayersTab } from "./wiki/PlayersTab";
import { TeamsTab } from "./wiki/TeamsTab";

// The wiki (roadmap 4.10): the places with who and what is there, the players, the teams, the special
// techniques and the items. Everything is read from the player's own cartridge (Rust world.rs), and
// every record leads to the others.

const tabs: [WikiTab, FilledName, string?][] = [["map", "map", "world"], ["items", "chest"], ["players", "player", "football"], ["teams", "pitch"], ["moves", "technique"]];
const views: Record<WikiTab, () => React.ReactNode> = { map: MapTab, players: PlayersTab, teams: TeamsTab, moves: MovesTab, items: ItemsTab };

/** `open`: the record the search (Ctrl K) leads to, a new object each time. */
export function Wiki({ game, open, onEdit }: { game: Game; open?: WikiTarget | null; onEdit?: (to: EditorTarget) => void }) {
  const { t, i18n } = useTranslation();
  const key = `${game.id}:${i18n.language}`;
  const [read, setRead] = useState<{ key: string; world?: World; error?: unknown } | null>(null);
  const world = read?.key === key ? read.world ?? null : null;
  const error = read?.key === key ? read.error : null;
  const [at, setAt] = useState<WikiTarget>(open ?? { tab: "map" });
  const [trail, setTrail] = useState<WikiFrame[]>([]);
  const [jump, setJump] = useState(0);
  const [kept] = useState(() => new Map<string, unknown>());
  const [notebook, setNotebook] = useState(() => ({ version: game.id, ids: readNotebook(game.id) }));
  const [marks, setMarks] = useState(() => ({ version: game.id, ids: readRecruitMarks(game.id) }));
  const main = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    facesOf(game.id);
    forgetMaps();
    kept.clear(); // the filters are words of the language
    setTrail([]); // a previous language's search is not restored by Back
    loadWorld(game.id, i18n.language).then((w) => { if (alive) setRead({ key, world: w }); }).catch((e) => { if (alive) setRead({ key, error: e ?? "?" }); });
    return () => { alive = false; };
  }, [game.id, i18n.language, key, kept]);

  const index = useMemo(() => world && indexWorld(world, { money: t("saveEdit.money"), friendship: t("saveEdit.friendship") }), [world, t]);
  const favorites = useMemo(() => index ? favoritePlayers(index, notebook.version === game.id ? notebook.ids : readNotebook(game.id)) : new Set<number>(), [index, notebook, game.id]);
  const toggleFavorite = useCallback((uid: number) => {
    if (!index) return;
    setNotebook((old) => ({ version: game.id, ids: toggleNotebook(index, old.version === game.id ? old.ids : readNotebook(game.id), uid) }));
  }, [game.id, index]);
  useEffect(() => { if (notebook.version === game.id) saveNotebook(game.id, notebook.ids); }, [game.id, notebook]);
  const marked = useMemo(() => index ? markedRecruits(index, marks.version === game.id ? marks.ids : readRecruitMarks(game.id)) : new Set<number>(), [index, marks, game.id]);
  const toggleMarked = useCallback((uid: number) => {
    if (!index) return;
    setMarks((old) => ({ version: game.id, ids: toggleRecruitMark(index, old.version === game.id ? old.ids : readRecruitMarks(game.id), uid) }));
  }, [game.id, index]);
  useEffect(() => { if (marks.version === game.id) saveRecruitMarks(game.id, marks.ids); }, [game.id, marks]);

  const show = useCallback((to: WikiTarget) => {
    setAt(to);
    // Remount even on a same-tab link, so useKept reads the new filter values.
    setJump((n) => n + 1);
  }, []);
  const go = useCallback((to: WikiTarget) => {
    const frame = rememberWikiFrame(at, kept);
    setTrail((l) => [...l.slice(-49), frame]);
    revealWikiTarget(kept, to);
    show(to);
  }, [at, kept, show]);
  const pick = useCallback((to: WikiTarget) => { kept.set(`last.${to.tab}`, to); setAt(to); }, [kept]);
  useEffect(() => { if (open) { setTrail([]); revealWikiTarget(kept, open); show(open); } }, [open, kept, show]);
  const back = () => {
    const frame = trail[trail.length - 1];
    if (frame) {
      restoreWikiFrame(kept, at, frame);
      setTrail((l) => l.slice(0, -1));
      show(frame.at);
      return true;
    }
    // A player's page opened directly by the search: back to its grid.
    if (at.tab === "players" && at.id !== undefined) {
      const to: WikiTarget = { tab: "players" };
      pick(to);
      show(to);
      return true;
    }
    return false;
  };
  usePageKeys({ back });
  // With the keys or a controller, the focus follows the link instead of being lost with the page left.
  useEffect(() => {
    if (!jump || !document.documentElement.classList.contains("key-nav")) return;
    const frame = requestAnimationFrame(() => {
      if (document.activeElement === document.body) document.querySelector<HTMLElement>(".wk .selected, .wk button")?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [jump, world]);

  const context = useMemo((): WikiContext | null => world && index && {
    version: game.id, world, index, favorites, toggleFavorite, marked, toggleMarked, at, go, pick, jump, kept, onEdit,
    nameOf: (id) => placeName(index, id, (place) => t("wiki.beside", { place })),
    regionOf: (id) => index.places.get(id)?.region ?? "",
    itemName: (id) => index.items.get(id) || `#${id}`,
  }, [game.id, world, index, favorites, toggleFavorite, marked, toggleMarked, at, go, pick, jump, kept, onEdit, t]);

  if (error != null) return (
    <>
      <PageTitle title={t("tabs.wiki")} />
      <div className="page"><Empty icon="map" title={t("wiki.unavailable")} text={errorText(error, t)} /></div>
    </>
  );
  if (!context) return <PageTitle title={t("tabs.wiki")}>{t("editor.loading")}</PageTitle>;
  const View = views[at.tab];
  const choose = (tab: WikiTab) => {
    setTrail([]);
    // The tab already shown: back to its list.
    const to = tab === at.tab ? { tab } : (kept.get(`last.${tab}`) as WikiTarget | undefined) ?? { tab };
    pick(to);
    setJump((n) => n + 1);
  };
  return (
    <Context.Provider value={context}>
      <PageTitle title={t("tabs.wiki")} className="settings-ttl wk-ttl">{(trail.length > 0 || (at.tab === "players" && at.id !== undefined)) && <Sk size="sm" onClick={back}>{t("hints.back")}</Sk>}</PageTitle>
      <div className="page work">
        <SideMenu label={t("tabs.wiki")} on={at.tab} onPick={(k) => choose(k as WikiTab)} into={main}
          parts={tabs.map(([id, icon, head]) => ({ id, icon, label: t(id === "map" || id === "moves" ? `wiki.${id}` : `editor.${id}`), head: head && t(`wiki.heads.${head}`) }))} />
        <div className="vp work-main" ref={main}><div className="wk"><View key={`${at.tab}:${jump}:${key}`} /></div></div>
      </div>
    </Context.Provider>
  );
}
