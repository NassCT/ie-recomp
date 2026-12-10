// Drop-down menus: change save, language, game.
import { Fragment, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { Art, GameThumb } from "../lib/art";
import { ago, cartridgeLanguages, saveName } from "../lib/format";
import type { Game, Language, Save } from "../data/types";
import { gameName } from "../data/source";
import { Region } from "./ui";
import { FireIce } from "./FireIce";

/** Under Home's "Change", or (`at`) under another button that opens it. */
export function SaveMenu({ saves, current, at, onPick, onManage, onImport }: { saves: Save[]; current: string; at?: CSSProperties; onPick: (id: string) => void; onManage: () => void; onImport: () => void }) {
  const { t, i18n } = useTranslation();
  return (
    <div className="menu" style={{ ...(at ?? { left: 620, bottom: 150 }), width: 400 }}>
      <div className="vt">{t("home.changeTitle")}<span>{t("home.count", { count: saves.length })}</span></div>
      {saves.map((s) => (
        <button key={s.id} className={`mi${s.id === current ? " on" : ""}`} onClick={() => onPick(s.id)}>
          <Art id={s.art} className="mthumb" />
          <div className="tx"><b>{saveName(t, s)}</b>
            <small>{t("home.menuInfo", { team: s.team, level: s.level, when: ago(t, s.lastPlayed, i18n.language) })}</small></div>
          {s.id === current && <Icon name="check" />}
        </button>
      ))}
      <div className="mfoot"><button onClick={onManage}><Icon name="save" /> {t("home.manage")}</button><button onClick={onImport}><Icon name="import" /> {t("home.import")}</button></div>
    </div>
  );
}

export function LangMenu({ langs, current, onPick }: { langs: Language[]; current: string; onPick: (c: string) => void }) {
  const { t } = useTranslation();
  return (
    <div className="menu" style={{ right: 96, top: 50, width: 330 }}>
      <div className="vt">{t("languages.title")}</div>
      {langs.map((l) => (
        <button key={l.code} className={`mi${l.code === current ? " on" : ""}`} onClick={() => onPick(l.code)}>
          <div className="tx"><b>{l.name}</b><small>{l.done >= 100 ? t("languages.complete") : t("languages.community", { pct: l.done })}</small></div>
          {l.code === current ? <Icon name="check" /> : l.done < 100 && <i className="pct"><i style={{ width: `${l.done}%` }} /></i>}
        </button>
      ))}
      <p className="note">{t("languages.note")}</p>
    </div>
  );
}

/** Inazuma Eleven 2's two versions of one region: Fire Storm (BEE?) and Blizzard (BEB?). */
interface Pair { fire: Game; ice: Game }
type Entry = { one: Game } | { pair: Pair };

/** The menu's order: Inazuma Eleven first, then Inazuma Eleven 2, whose two versions of a region
 *  make one entry (a version without its other half stays alone). */
function entries(games: Game[]): [string, Entry[]][] {
  const family = (g: Game) => g.game ?? "ie2";
  const families = [...new Set(games.map(family))].sort((a, b) => (a === "ie1" ? -1 : b === "ie1" ? 1 : 0));
  return families.map((f) => {
    const list = games.filter((g) => family(g) === f);
    const out: Entry[] = [];
    const used = new Set<string>();
    for (const g of list) {
      if (used.has(g.id)) continue;
      const fire = f === "ie2" && g.id[2] === "E" ? g : undefined;
      const ice = f === "ie2" && g.id[2] === "B" ? g : undefined;
      const other = list.find((o) => !used.has(o.id) && o.id !== g.id && o.id[3] === g.id[3] && o.region === g.region && o.id[2] === (fire ? "B" : "E"));
      if ((fire || ice) && other) {
        out.push({ pair: fire ? { fire, ice: other } : { fire: other, ice: ice! } });
        used.add(other.id);
      } else out.push({ one: g });
      used.add(g.id);
    }
    return [f, out];
  });
}

/** A version's state under its name: ready, to add, waiting for its kit, not supported. */
function status(t: (k: string) => string, g: Game) {
  return g.supported === false ? t("games.notSupported") : !g.ready ? t("games.toAdd") : g.playable === false ? t("games.waitsKit") : t("games.ready");
}

/** The games and their versions: Inazuma Eleven (FR, EU, IT, JP), then Inazuma Eleven 2, each
 *  region one card with Fire Storm and Blizzard side by side (FireIce). Every version shows its
 *  region and the language of its cartridge. A given cartridge is played at once; another one
 *  asks for its cartridge (home page); the Japanese IE1 is shown, greyed: not supported yet. */
export function GameMenu({ games, current, onPick, onAdd }: { games: Game[]; current: string; onPick: (id: string) => void; onAdd: () => void }) {
  const { t } = useTranslation();
  const groups = entries(games);
  const region = (g: Game) => <Region code={g.region} title={t(`regions.${g.region}`, { defaultValue: g.region })} lang={cartridgeLanguages(g.languages)} />;
  return (
    <div className="menu gmenu" style={{ left: 150, top: 50, width: 540 }}>
      <div className="vt">{t("games.choose")}</div>
      {groups.map(([family, list]) => (<Fragment key={family}>
        {groups.length > 1 && <div className="mgame">{t(`games.family.${family}`)}</div>}
        {list.map((e) => "pair" in e
          ? <FireIce key={e.pair.fire.id} pair={e.pair} current={current} region={region(e.pair.fire)} status={(g) => status(t, g)} onPick={onPick} />
          : (() => {
            const g = e.one, off = g.supported === false;
            return (
              <button key={g.id} className={`mi${g.id === current ? " on" : ""}${g.ready && !off ? "" : " dim"}`} disabled={off} onClick={() => onPick(g.id)}>
                <GameThumb game={g} className="mthumb" />
                <div className="tx"><b>{gameName(t, g)} {region(g)}</b>
                  <small>{status(t, g)}</small></div>
                {g.id === current ? <Icon name="check" /> : !g.ready && !off && <span className="sk sm"><Icon name="import" /> {t("games.add")}</span>}
              </button>
            );
          })())}
      </Fragment>))}
      <div className="mfoot"><button onClick={onAdd}><Icon name="folder" /> {t("games.addCartridge")}</button></div>
      <p className="note">{t("games.later")}</p>
    </div>
  );
}
