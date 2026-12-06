import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk, Toggle } from "../components/ui";
import type { FilledName } from "../icons/Icon";
import { getPadChoice, padChoices, setPadChoice } from "../lib/pad";

const sections: [string, FilledName][] = [
  ["affichage", "monitor"], ["son", "speaker"], ["commandes", "pad"], ["langue", "globe"], ["majs", "refresh"], ["dossiers", "folder"], ["apropos", "info"],
];

function Opt({ k, children }: { k: string; children: ReactNode }) {
  const { t } = useTranslation();
  return <div className="opt"><div className="tx"><b>{t(`parametres.${k}.nom`)}</b><small>{t(`parametres.${k}.desc`)}</small></div>{children}</div>;
}
function Seg({ items, value, onChange }: { items: string[]; value: number; onChange: (i: number) => void }) {
  return <div className="seg">{items.map((label, i) => <Sk key={label} size="sm" on={i === value} onClick={() => onChange(i)}>{label}</Sk>)}</div>;
}

export function Parametres() {
  const { t } = useTranslation();
  // La section peut venir de l'adresse (#parametres/commandes), pratique pour les captures.
  const [section, setSection] = useState(() => { const h = location.hash.split("/")[1]; return sections.some(([id]) => id === h) ? h : "affichage"; });
  const [pad, setPad] = useState(getPadChoice);
  const [mode, setMode] = useState(1), [scale, setScale] = useState(2), [layout, setLayout] = useState(0), [smooth, setSmooth] = useState(0);
  const [vsync, setVsync] = useState(true);
  return (
    <>
      <div className="ttl"><h1>{t("parametres.titre")}</h1><span>{t("parametres.sousTitre")}</span></div>
      <div className="tools"><Sk size="sm" icon="refresh">{t("parametres.reinitialiser")}</Sk></div>
      <div className="page settings">
        <div className="side-menu">
          {sections.map(([id, icon]) => <Sk key={id} icon={icon} on={section === id} onClick={() => setSection(id)}>{t(`parametres.sections.${id}`)}</Sk>)}
        </div>
        <div className="vp opts">
          <div className="vt">{t(`parametres.sections.${section}`)}</div>
          {section === "affichage" ? (
            <>
              <Opt k="mode"><Seg items={[t("parametres.mode.fenetre"), t("parametres.mode.plein"), t("parametres.mode.sansBordure")]} value={mode} onChange={setMode} /></Opt>
              <Opt k="nettete"><Seg items={["×1", "×2", "×3", "×4"]} value={scale} onChange={setScale} /></Opt>
              <Opt k="ecrans"><Seg items={[t("parametres.ecrans.cote"), t("parametres.ecrans.empiles"), t("parametres.ecrans.seul")]} value={layout} onChange={setLayout} /></Opt>
              <Opt k="lissage"><Seg items={[t("parametres.lissage.net"), t("parametres.lissage.lisse")]} value={smooth} onChange={setSmooth} /></Opt>
              <Opt k="luminosite"><div className="slider"><Bar value={0.6} /><em>60 %</em></div></Opt>
              <Opt k="vsync"><Toggle on={vsync} onChange={setVsync} /></Opt>
            </>
          ) : section === "commandes" ? (
            <Opt k="icones"><Seg items={padChoices.map((c) => t(`parametres.icones.choix.${c}`))} value={padChoices.indexOf(pad)}
              onChange={(i) => { setPad(padChoices[i]); setPadChoice(padChoices[i]); }} /></Opt>
          ) : <p style={{ color: "var(--mute)" }}>{t("parametres.aVenir")}</p>}
        </div>
      </div>
    </>
  );
}
