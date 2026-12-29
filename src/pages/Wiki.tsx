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
  const [world, setWorld] = useState<World | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [at, setAt] = useState<WikiTarget>(open ?? { tab: "map" });
  const [trail, setTrail] = useState<WikiTarget[]>([]);
  const [jump, setJump] = useState(0);
  const [searched, setSearched] = useState(0);
  const [kept] = useState(() => new Map<string, unknown>());
  const main = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    facesOf(game.id);
    forgetMaps();
    kept.clear(); // the filters are words of the language
    loadWorld(game.id, i18n.language).then((w) => { if (alive) { setWorld(w); setError(null); } }).catch((e) => { if (alive) setError(e ?? "?"); });
    return () => { alive = false; };
  }, [game.id, i18n.language, kept]);

  const index = useMemo(() => world && indexWorld(world, { money: t("saveEdit.money"), friendship: t("saveEdit.friendship") }), [world, t]);
  const show = useCallback((to: WikiTarget, back = false) => {
    // A link leads to its record even when a filter of the tab would hide it; going back finds the filters again.
    if (!back) kept.delete(to.tab === "moves" ? "moves" : `${to.tab}.query`);
    kept.set(`last.${to.tab}`, to);
    setAt(to);
    setJump((n) => n + 1);
  }, [kept]);
  const go = useCallback((to: WikiTarget) => { setTrail((l) => [...l.slice(-49), at]); show(to); }, [at, show]);
  const pick = useCallback((to: WikiTarget) => { kept.set(`last.${to.tab}`, to); setAt(to); }, [kept]);
  useEffect(() => { if (open) { setTrail([]); show(open); setSearched((n) => n + 1); } }, [open, show]);
  const back = () => {
    // A player's page opened by the search or by the tab: back to the grid.
    const to = trail[trail.length - 1] ?? (at.tab === "players" && at.id !== undefined ? { tab: "players" } : undefined);
    if (!to) return false;
    setTrail((l) => l.slice(0, -1));
    show(to, true);
    return true;
  };
  usePageKeys({ back });
  // With the keys or a controller, the focus follows the link instead of being lost with the page left.
  useEffect(() => {
    if (!jump || !document.documentElement.classList.contains("key-nav")) return;
    const frame = requestAnimationFrame(() => {
      if (document.activeElement === document.body) document.querySelector<HTMLElement>(".wk .selected, .wk button")?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [jump]);

  const context = useMemo((): WikiContext | null => world && index && {
    world, index, at, go, pick, jump, kept, onEdit,
    nameOf: (id) => placeName(index, id, (place) => t("wiki.beside", { place })),
    regionOf: (id) => index.places.get(id)?.region ?? "",
    itemName: (id) => index.items.get(id) || `#${id}`,
  }, [world, index, at, go, pick, jump, kept, onEdit, t]);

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
    if (tab !== at.tab) setJump((n) => n + 1);
  };
  return (
    <Context.Provider value={context}>
      <PageTitle title={t("tabs.wiki")} className="settings-ttl wk-ttl">{(trail.length > 0 || (at.tab === "players" && at.id !== undefined)) && <Sk size="sm" onClick={back}>{t("hints.back")}</Sk>}</PageTitle>
      <div className="page work">
        <SideMenu label={t("tabs.wiki")} on={at.tab} onPick={(k) => choose(k as WikiTab)} into={main}
          parts={tabs.map(([id, icon, head]) => ({ id, icon, label: t(id === "map" || id === "moves" ? `wiki.${id}` : `editor.${id}`), head: head && t(`wiki.heads.${head}`) }))} />
        <div className="vp work-main" ref={main}><div className="wk"><View key={`${at.tab}:${searched}:${i18n.language}`} /></div></div>
      </div>
    </Context.Provider>
  );
}
