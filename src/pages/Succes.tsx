import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk } from "../components/ui";
import { Icon, LineIcon } from "../icons/Icon";
import type { Achievement, Save } from "../data/types";

type Filter = "tous" | "debloques" | "enCours" | "verrouilles";
const state = (a: Achievement) => (a.progress >= 1 ? "unlocked" : a.progress > 0 ? "progress" : "locked");

/** Nom et description d'un succès à partir de son identifiant (chapter_03 → « Chapitre 3 »). */
function useLabel() {
  const { t } = useTranslation();
  return (id: string) => {
    const m = id.match(/^(chapter|level|members|play)_(\d+)h?$/);
    const key = m ? m[1] : id;
    const n = m ? Number(m[2]) : undefined;
    return { name: t(`succes.liste.${key}.nom`, { n }), desc: t(`succes.liste.${key}.desc`, { n }) };
  };
}

export function Succes({ list, save }: { list: Achievement[]; save: Save }) {
  const { t } = useTranslation();
  const label = useLabel();
  const [filter, setFilter] = useState<Filter>("tous");
  const got = list.filter((a) => a.progress >= 1).length;
  const shown = list.filter((a) => filter === "tous" || (filter === "debloques" && a.progress >= 1)
    || (filter === "enCours" && a.progress > 0 && a.progress < 1) || (filter === "verrouilles" && a.progress === 0));
  return (
    <>
      <div className="ttl"><h1>{t("succes.titre")}</h1><span>{t("succes.sauvegarde", { nom: t("accueil.carteNom", { joueur: save.player, chapitre: save.chapter }) })}</span></div>
      <div className="tools"><Sk size="sm" icon="save">{t("accueil.carteNom", { joueur: save.player, chapitre: save.chapter })} <LineIcon name="down" /></Sk></div>
      <div className="vp summary">
        <div className="big">{got}<small>/ {list.length}</small></div>
        <div className="pb"><div className="row2">{t("succes.progression")}<b>{Math.round((100 * got) / list.length)} %</b></div><Bar value={got / list.length} /></div>
        <div className="filters">
          {(["tous", "debloques", "enCours", "verrouilles"] as Filter[]).map((f) => <Sk key={f} size="sm" on={filter === f} onClick={() => setFilter(f)}>{t(`succes.${f}`)}</Sk>)}
        </div>
      </div>
      <div className="agrid">
        {shown.map((a) => {
          const { name, desc } = label(a.id);
          const st = state(a);
          return (
            <div key={a.id} className={`ach ${st}`}>
              <div className="emblem"><Icon name={a.icon} /></div>
              <div className="tx"><b>{name}</b><small>{desc}</small></div>
              <div className="r">
                {st === "unlocked" && <i className="okb"><Icon name="check" /></i>}
                {st === "progress" && <><Bar value={a.progress} /><em>{Math.round(a.progress * 100)} %</em></>}
                {st === "locked" && <Icon name="lock" />}
              </div>
            </div>
          );
        })}
      </div>
    </>
  );
}
