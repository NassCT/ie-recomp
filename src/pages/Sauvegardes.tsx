import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, Chapters, Sk } from "../components/ui";
import { Icon } from "../icons/Icon";
import { Art } from "../lib/art";
import { ago, playTime, saveName, saveNameParts } from "../lib/format";
import { rules, unlockedCount } from "../data/achievements";
import type { Save } from "../data/types";

type Sort = "recentes" | "chapitre" | "niveau";
const sorters: Record<Sort, (a: Save, b: Save) => number> = {
  recentes: (a, b) => b.lastPlayed.localeCompare(a.lastPlayed),
  chapitre: (a, b) => b.chapter - a.chapter,
  niveau: (a, b) => b.level - a.level,
};

export interface SaveActions { onImport: () => void; onDuplicate: (id: string) => void; onRename: (id: string) => void; onBackups: (id: string) => void; onExport: (id: string) => void; onDelete: (id: string) => void }

export function Sauvegardes({ saves, current, running, onPick, onPlay, actions }: { saves: Save[]; current: string; running: boolean; onPick: (id: string) => void; onPlay: () => void; actions: SaveActions }) {
  const { t, i18n } = useTranslation();
  const [sort, setSort] = useState<Sort>("recentes");
  const s = saves.find((x) => x.id === current) ?? saves[0];
  const when = (x: Save) => ago(t, x.lastPlayed, i18n.language);
  const name = (x: Save) => saveName(t, x);
  return (
    <>
      <div className="ttl"><h1>{t("sauvegardes.titre")}</h1><span>{t("sauvegardes.compte", { count: saves.length, jeu: t("jeux.feu") })}</span></div>
      <div className="tools">
        {(["recentes", "chapitre", "niveau"] as Sort[]).map((k) => (
          <Sk key={k} size="sm" icon={k === "recentes" ? "clock" : undefined} on={sort === k} onClick={() => setSort(k)}>{t(`sauvegardes.${k}`)}</Sk>
        ))}
        <Sk size="sm" icon="import" onClick={actions.onImport}>{t("sauvegardes.importer")}</Sk>
      </div>
      <div className="page split">
        <div className="list">
          {[...saves].sort(sorters[sort]).map((x) => (
            <button key={x.id} className={`row save-row${x.id === s.id ? " picked" : ""}`} onClick={() => onPick(x.id)} onDoubleClick={onPlay}>
              <Art id={x.art} className="thumb-row" />
              <div><b className="nm2" title={name(x)}><span>{saveNameParts(t, x)[0]}</span>{saveNameParts(t, x)[1] && <em>{saveNameParts(t, x)[1]}</em>}</b><div className="sub">{x.team} · {playTime(t, x.playMinutes)} · {when(x)}</div></div>
              <Chapters done={x.chapter} />
              <div className="n"><small>{t("accueil.niveau")}</small>{x.level}</div>
            </button>
          ))}
          <button className="drop" onClick={actions.onImport}><Icon name="import" /> {t("sauvegardes.importerSav")}</button>
          <div className="tip"><Icon name="folder" /> {t("sauvegardes.dossier")}</div>
        </div>
        <div className="vp detail">
          <Art id={s.art} className="img">
            <div className="nm"><span>{t("sauvegardes.choisie")}</span><b>{name(s)}</b></div>
          </Art>
          <div className="stats">
            <div><small>{t("sauvegardes.niveau")}</small><b>{s.level}</b></div>
            <div><small>{t("sauvegardes.effectif")}</small><b>{s.members}</b></div>
            <div><small>{t("sauvegardes.temps")}</small><b>{playTime(t, s.playMinutes)}</b></div>
            <div><small>{t("sauvegardes.succes")}</small><b>{unlockedCount(s)}/{rules.length}</b></div>
          </div>
          <div className="row2">{t("sauvegardes.equipe", { equipe: s.team, quand: when(s) })}<b>{t("sauvegardes.chapitreSur", { chapitre: s.chapter })}</b></div>
          <Chapters done={s.chapter} />
          <div className="actions">
            <Act compact label={t(running ? "accueil.enJeu" : "sauvegardes.jouer")} busy={running} onClick={onPlay} />
            <Sk size="lg" icon="copy" onClick={() => actions.onDuplicate(s.id)}>{t("sauvegardes.dupliquer")}</Sk>
            <Sk size="lg" icon="pen" className="icon-only" title={t("sauvegardes.renommer")} onClick={() => actions.onRename(s.id)} />
            <Sk size="lg" icon="clock" className="icon-only" title={t("copies.titre")} onClick={() => actions.onBackups(s.id)} />
            <Sk size="lg" icon="folder" className="icon-only" title={t("sauvegardes.exporter")} onClick={() => actions.onExport(s.id)} />
            <Sk size="lg" red icon="trash" className="icon-only" title={t("sauvegardes.supprimer")} onClick={() => actions.onDelete(s.id)} />
          </div>
        </div>
      </div>
    </>
  );
}
