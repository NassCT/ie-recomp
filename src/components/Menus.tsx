// Menus déroulants : changer de sauvegarde, langue, jeu.
import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { Art } from "../lib/art";
import { ago } from "../lib/format";
import type { Game, Language, Save } from "../data/types";

export function SaveMenu({ saves, current, onPick, onManage, onImport }: { saves: Save[]; current: string; onPick: (id: string) => void; onManage: () => void; onImport: () => void }) {
  const { t, i18n } = useTranslation();
  return (
    <div className="menu" style={{ left: 620, bottom: 150, width: 400 }}>
      <div className="vt">{t("accueil.changerTitre")}<span>{t("accueil.nb", { count: saves.length })}</span></div>
      {saves.map((s) => (
        <button key={s.id} className={`mi${s.id === current ? " on" : ""}`} onClick={() => onPick(s.id)}>
          <Art id={s.art} className="mthumb" />
          <div className="tx"><b>{t("accueil.carteNom", { joueur: s.player, chapitre: s.chapter })}</b>
            <small>{t("accueil.menuInfo", { equipe: s.team, niveau: s.level, quand: ago(t, s.lastPlayed, i18n.language) })}</small></div>
          {s.id === current && <Icon name="check" />}
        </button>
      ))}
      <div className="mfoot"><button onClick={onManage}><Icon name="save" /> {t("accueil.gerer")}</button><button onClick={onImport}><Icon name="import" /> {t("accueil.importer")}</button></div>
    </div>
  );
}

export function LangMenu({ langs, current, onPick }: { langs: Language[]; current: string; onPick: (c: string) => void }) {
  const { t } = useTranslation();
  return (
    <div className="menu" style={{ right: 96, top: 50, width: 330 }}>
      <div className="vt">{t("langues.titre")}</div>
      {langs.map((l) => (
        <button key={l.code} className={`mi${l.code === current ? " on" : ""}`} onClick={() => onPick(l.code)}>
          <div className="tx"><b>{l.name}</b><small>{l.done >= 100 ? t("langues.complet") : t("langues.communaute", { pct: l.done })}</small></div>
          {l.code === current ? <Icon name="check" /> : l.done < 100 && <i className="pct"><i style={{ width: `${l.done}%` }} /></i>}
        </button>
      ))}
      <div className="mfoot"><button><Icon name="globe" /> {t("langues.ajouter")}</button></div>
      <p className="note">{t("langues.note")}</p>
    </div>
  );
}

export function GameMenu({ games, current, onPick }: { games: Game[]; current: string; onPick: (id: string) => void }) {
  const { t } = useTranslation();
  return (
    <div className="menu" style={{ left: 150, top: 50, width: 380 }}>
      <div className="vt">{t("jeux.choisir")}</div>
      {games.map((g) => (
        <button key={g.id} className={`mi${g.id === current ? " on" : ""}${g.ready ? "" : " dim"}`} onClick={() => g.ready && onPick(g.id)}>
          <Art id={g.art} className="mthumb" />
          <div className="tx"><b>{t(g.nameKey)} · {g.region}</b><small>{g.ready ? t("jeux.pret") : t("jeux.aAjouter")}</small></div>
          {g.id === current ? <Icon name="check" /> : !g.ready && <span className="sk sm"><Icon name="import" /> {t("jeux.ajouter")}</span>}
        </button>
      ))}
      <div className="mfoot"><button><Icon name="folder" /> {t("jeux.ajouterCartouche")}</button></div>
      <p className="note">{t("jeux.plusTard")}</p>
    </div>
  );
}
