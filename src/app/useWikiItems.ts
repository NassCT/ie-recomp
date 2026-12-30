// What Ctrl K finds in the wiki, when the feature is offered and search is open.
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SearchItem } from "../components/Search";
import type { WikiTarget } from "../pages/wiki/context";
import type { World } from "../data/types";
import type { buildWikiSearchItems } from "./wikiSearch";

/** `game`: the cartridge in use, null while the search is closed (no module or data read then). */
export function useWikiItems(game: string | null, open: (to: WikiTarget) => void): SearchItem[] {
  const { t, i18n } = useTranslation();
  const [read, setRead] = useState<{ key: string; world: World; build: typeof buildWikiSearchItems } | null>(null);
  const key = `${game} ${i18n.language}`;
  useEffect(() => {
    if (!game) return;
    let alive = true;
    const lang = i18n.language;
    void import("./wikiSearch").then(async (module) => {
      if (!alive) return;
      const world = await module.loadSearchWorld(game, lang);
      if (alive) setRead({ key, world, build: module.buildWikiSearchItems });
    }).catch(() => {}); // no cartridge or unsupported data: search works without wiki records
    return () => { alive = false; };
  }, [game, i18n.language, key]);
  const active = game && read?.key === key ? read : null;
  return useMemo(() => active ? active.build(active.world, open, t) : [], [active, open, t]);
}
