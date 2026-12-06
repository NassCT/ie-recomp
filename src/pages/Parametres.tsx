import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk, Toggle } from "../components/ui";
import type { FilledName } from "../icons/Icon";
import { getPadChoice, padChoices, setPadChoice } from "../lib/pad";
import { size } from "../lib/format";
import type { Note } from "../components/Dialogs";
import { TokenForm } from "../components/News";
import { forgetToken, newer, updateStatus, type UpdateStatus, backupSettings, folders, importInstall, openFolder, setBackupSettings, type BackupSettings, type BackupUsage, type Folders } from "../data/source";

const sections: [string, FilledName][] = [
  ["affichage", "monitor"], ["son", "speaker"], ["commandes", "pad"], ["sauvegardes", "save"], ["langue", "globe"], ["majs", "refresh"], ["dossiers", "folder"], ["apropos", "info"],
];

function Opt({ k, children }: { k: string; children: ReactNode }) {
  const { t } = useTranslation();
  return <div className="opt"><div className="tx"><b>{t(`parametres.${k}.nom`)}</b><small>{t(`parametres.${k}.desc`)}</small></div>{children}</div>;
}
function Seg({ items, value, onChange }: { items: string[]; value: number; onChange: (i: number) => void }) {
  return <div className="seg">{items.map((label, i) => <Sk key={label} size="sm" on={i === value} onClick={() => onChange(i)}>{label}</Sk>)}</div>;
}

/** Les places possibles pour les copies de sécurité, en Mo ; 0 = illimitée (fiche 0005). */
const places = [50, 100, 250, 500, 1024, 0];

function Copies({ onNote }: { onNote: (n: Note) => void }) {
  const { t, i18n } = useTranslation();
  const [conf, setConf] = useState<BackupSettings | null>(null);
  const [usage, setUsage] = useState<BackupUsage | null>(null);
  useEffect(() => { backupSettings().then(([c, u]) => { setConf(c); setUsage(u); }).catch((e) => onNote({ text: String(e), error: true })); }, [onNote]);
  if (!conf || !usage) return null;
  const change = (c: BackupSettings) => { setConf(c); setBackupSettings(c).then(setUsage).catch((e) => onNote({ text: String(e).replace(/^Error: /, ""), error: true })); };
  const label = (mb: number) => (mb === 0 ? t("parametres.place.illimitee") : size(t, mb * 1024 * 1024, i18n.language));
  const max = usage.maxMb * 1024 * 1024;
  return (
    <>
      <Opt k="copies"><Toggle on={conf.enabled} onChange={(v) => change({ ...conf, enabled: v })} /></Opt>
      <Opt k="place"><Seg items={places.map(label)} value={Math.max(0, places.indexOf(conf.maxMb))} onChange={(i) => change({ ...conf, maxMb: places[i] })} /></Opt>
      <div className="opt usage">
        <div className="tx"><b>{t("parametres.utilisee.nom")}</b><small>{t("parametres.utilisee.copies", { count: usage.copies })}</small></div>
        <div className="usage-bar">
          <Bar value={max ? Math.min(1, usage.bytes / max) : 0} />
          <em>{max ? t("parametres.utilisee.sur", { utilise: size(t, usage.bytes, i18n.language), max: label(usage.maxMb) }) : t("parametres.utilisee.seule", { utilise: size(t, usage.bytes, i18n.language) })}</em>
        </div>
      </div>
      <Opt k="rapides"><Toggle on={conf.states} onChange={(v) => change({ ...conf, states: v })} /></Opt>
      <Opt k="dossierCopies"><Sk size="sm" icon="folder" onClick={() => openFolder("copies")}>{t("app.ouvrir")}</Sk></Opt>
    </>
  );
}

/** Mises à jour : les versions installées et publiées, le jeton (changer, oublier). */
function Majs({ onNote, onNews }: { onNote: (n: Note) => void; onNews: () => void }) {
  const { t } = useTranslation();
  const [st, setSt] = useState<UpdateStatus | null>(null);
  const [changing, setChanging] = useState(false);
  const load = () => updateStatus().then(setSt).catch(() => {});
  useEffect(() => { load(); }, []);
  if (!st) return null;
  const line = (k: "launcher" | "kit") => {
    const v = st[k];
    return (
      <div className="opt"><div className="tx"><b>{t(`maj.cible.${k}`)}</b>
        <small>{t("parametres.majs.installee", { version: v.current ?? "—" })}{v.latest ? " · " + t(newer(v) ? "parametres.majs.prete" : "parametres.majs.derniere", { version: v.latest }) : ""}</small></div>
        {newer(v) && <Sk size="sm" icon="refresh" on onClick={onNews}>{t("nouveautes.maj")}</Sk>}
      </div>
    );
  };
  return (
    <>
      {line("launcher")}
      {line("kit")}
      {st.error && <p className="token-err">{st.error}</p>}
      <div className="opt"><div className="tx"><b>{t("parametres.majs.jeton")}</b><small>{t(st.token ? "parametres.majs.jetonRange" : "parametres.majs.jetonAbsent")}</small></div>
        <div className="seg">
          <Sk size="sm" icon="pen" onClick={() => setChanging(!changing)}>{t(st.token ? "parametres.majs.changer" : "parametres.majs.coller")}</Sk>
          {st.token && <Sk size="sm" red icon="trash" onClick={() => forgetToken().then(load).then(() => onNote({ text: t("parametres.majs.oublie") })).catch((e) => onNote({ text: String(e), error: true }))}>{t("parametres.majs.oublier")}</Sk>}
        </div>
      </div>
      {changing && <div className="opt"><TokenForm onSave={(v) => import("../data/source").then((m) => m.setToken(v)).then(() => { setChanging(false); load(); onNote({ text: t("parametres.majs.enregistre") }); })} /></div>}
    </>
  );
}

function Dossiers({ onNote }: { onNote: (n: Note) => void }) {
  const { t } = useTranslation();
  const [f, setF] = useState<Folders | null>(null);
  useEffect(() => { folders().then(setF).catch(() => {}); }, []);
  const row = (k: string, path: string | undefined, name: "donnees" | "screenshots" | "jeu") => (
    <div className="opt"><div className="tx"><b>{t(`parametres.${k}.nom`)}</b><small className="path" title={path}>{path}</small></div>
      <Sk size="sm" icon="folder" onClick={() => openFolder(name)}>{t("app.ouvrir")}</Sk></div>
  );
  const reprendre = () => importInstall().then((r) => {
    if (r) onNote({ text: t("parametres.reprendre.fait", { saves: r.saves, mods: r.mods, captures: r.shots }) });
  }).catch((e) => onNote({ text: String(e).replace(/^Error: /, ""), error: true }));
  return (
    <>
      {row("donnees", f?.data, "donnees")}
      {row("captures", f?.shots, "screenshots")}
      {row("jeuPrepare", f?.game, "jeu")}
      <Opt k="reprendre"><Sk size="sm" icon="import" onClick={reprendre}>{t("parametres.reprendre.bouton")}</Sk></Opt>
    </>
  );
}

export function Parametres({ onNote, onNews }: { onNote: (n: Note) => void; onNews: () => void }) {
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
          ) : section === "sauvegardes" ? <Copies onNote={onNote} />
            : section === "dossiers" ? <Dossiers onNote={onNote} />
            : section === "majs" ? <Majs onNote={onNote} onNews={onNews} />
            : <p style={{ color: "var(--mute)" }}>{t("parametres.aVenir")}</p>}
        </div>
      </div>
    </>
  );
}
