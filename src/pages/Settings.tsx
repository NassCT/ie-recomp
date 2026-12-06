import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk, Toggle } from "../components/ui";
import type { FilledName } from "../icons/Icon";
import { getPadChoice, padChoices, setPadChoice } from "../lib/pad";
import { size } from "../lib/format";
import type { Note } from "../components/Dialogs";
import { errorText } from "../lib/errors";
import { newer, updateStatus, type UpdateStatus, backupSettings, folders, importInstall, openFolder, setBackupSettings, type BackupSettings, type BackupUsage, type Folders } from "../data/source";

const sections: [string, FilledName][] = [
  ["display", "monitor"], ["sound", "speaker"], ["controls", "pad"], ["saves", "save"], ["language", "globe"], ["updates", "refresh"], ["folders", "folder"], ["about", "info"],
];

function Opt({ k, children }: { k: string; children: ReactNode }) {
  const { t } = useTranslation();
  return <div className="opt"><div className="tx"><b>{t(`settings.${k}.name`)}</b><small>{t(`settings.${k}.desc`)}</small></div>{children}</div>;
}
function Seg({ items, value, onChange }: { items: string[]; value: number; onChange: (i: number) => void }) {
  return <div className="seg">{items.map((label, i) => <Sk key={label} size="sm" on={i === value} onClick={() => onChange(i)}>{label}</Sk>)}</div>;
}

/** The possible spaces for safety copies, in MB; 0 = unlimited (decision 0005). */
const spaces = [50, 100, 250, 500, 1024, 0];

function BackupsSection({ onNote }: { onNote: (n: Note) => void }) {
  const { t, i18n } = useTranslation();
  const [conf, setConf] = useState<BackupSettings | null>(null);
  const [usage, setUsage] = useState<BackupUsage | null>(null);
  useEffect(() => { backupSettings().then(([c, u]) => { setConf(c); setUsage(u); }).catch((e) => onNote({ text: errorText(e, t), error: true })); }, [onNote, t]);
  if (!conf || !usage) return null;
  const change = (c: BackupSettings) => { setConf(c); setBackupSettings(c).then(setUsage).catch((e) => onNote({ text: errorText(e, t), error: true })); };
  const label = (mb: number) => (mb === 0 ? t("settings.space.unlimited") : size(t, mb * 1024 * 1024, i18n.language));
  const max = usage.maxMb * 1024 * 1024;
  return (
    <>
      <Opt k="backups"><Toggle on={conf.enabled} onChange={(v) => change({ ...conf, enabled: v })} /></Opt>
      <Opt k="space"><Seg items={spaces.map(label)} value={Math.max(0, spaces.indexOf(conf.maxMb))} onChange={(i) => change({ ...conf, maxMb: spaces[i] })} /></Opt>
      <div className="opt usage">
        <div className="tx"><b>{t("settings.used.name")}</b><small>{t("settings.used.backups", { count: usage.copies })}</small></div>
        <div className="usage-bar">
          <Bar value={max ? Math.min(1, usage.bytes / max) : 0} />
          <em>{max ? t("settings.used.ofMax", { used: size(t, usage.bytes, i18n.language), max: label(usage.maxMb) }) : t("settings.used.total", { used: size(t, usage.bytes, i18n.language) })}</em>
        </div>
      </div>
      <Opt k="states"><Toggle on={conf.states} onChange={(v) => change({ ...conf, states: v })} /></Opt>
      <Opt k="backupsFolder"><Sk size="sm" icon="folder" onClick={() => openFolder("backups")}>{t("app.open")}</Sk></Opt>
    </>
  );
}

/** Updates: the installed and published versions. */
function UpdatesSection({ onNews }: { onNews: () => void }) {
  const { t } = useTranslation();
  const [st, setSt] = useState<UpdateStatus | null>(null);
  const load = () => updateStatus().then(setSt).catch(() => {});
  useEffect(() => { load(); }, []);
  if (!st) return null;
  const line = (k: "launcher" | "kit") => {
    const v = st[k];
    return (
      <div className="opt"><div className="tx"><b>{t(`update.target.${k}`)}</b>
        <small>{t("settings.updates.installed", { version: v.current ?? "—" })}{v.latest ? " · " + t(newer(v) ? "settings.updates.ready" : "settings.updates.latest", { version: v.latest }) : ""}</small></div>
        {newer(v) && <Sk size="sm" icon="refresh" on onClick={onNews}>{t("news.update")}</Sk>}
      </div>
    );
  };
  return (
    <>
      {line("launcher")}
      {line("kit")}
      {st.error && <p className="msg-err">{errorText(st.error, t)}</p>}
      <div className="opt"><div className="tx"><b>{t("settings.updates.check")}</b><small>{t("settings.updates.source")}</small></div>
        <Sk size="sm" icon="refresh" onClick={load}>{t("update.check")}</Sk></div>
    </>
  );
}

function FoldersSection({ onNote }: { onNote: (n: Note) => void }) {
  const { t } = useTranslation();
  const [f, setF] = useState<Folders | null>(null);
  useEffect(() => { folders().then(setF).catch(() => {}); }, []);
  const row = (k: string, path: string | undefined, name: "data" | "shots" | "game") => (
    <div className="opt"><div className="tx"><b>{t(`settings.${k}.name`)}</b><small className="path" title={path}>{path}</small></div>
      <Sk size="sm" icon="folder" onClick={() => openFolder(name)}>{t("app.open")}</Sk></div>
  );
  const importOld = () => importInstall().then((r) => {
    if (r) onNote({ text: t("settings.importInstall.done", { saves: r.saves, mods: r.mods, shots: r.shots }) });
  }).catch((e) => onNote({ text: errorText(e, t), error: true }));
  return (
    <>
      {row("data", f?.data, "data")}
      {row("shots", f?.shots, "shots")}
      {row("game", f?.game, "game")}
      <Opt k="importInstall"><Sk size="sm" icon="import" onClick={importOld}>{t("settings.importInstall.button")}</Sk></Opt>
    </>
  );
}

export function Settings({ onNote, onNews }: { onNote: (n: Note) => void; onNews: () => void }) {
  const { t } = useTranslation();
  // The section may come from the address (#settings/controls), handy for screenshots.
  const [section, setSection] = useState(() => { const h = location.hash.split("/")[1]; return sections.some(([id]) => id === h) ? h : "display"; });
  const [pad, setPad] = useState(getPadChoice);
  const [mode, setMode] = useState(1), [scale, setScale] = useState(2), [layout, setLayout] = useState(0), [smooth, setSmooth] = useState(0);
  const [vsync, setVsync] = useState(true);
  return (
    <>
      <div className="ttl"><h1>{t("settings.title")}</h1><span>{t("settings.subtitle")}</span></div>
      <div className="tools"><Sk size="sm" icon="refresh">{t("settings.reset")}</Sk></div>
      <div className="page settings">
        <div className="side-menu">
          {sections.map(([id, icon]) => <Sk key={id} icon={icon} on={section === id} onClick={() => setSection(id)}>{t(`settings.sections.${id}`)}</Sk>)}
        </div>
        <div className="vp opts">
          <div className="vt">{t(`settings.sections.${section}`)}</div>
          {section === "display" ? (
            <>
              <Opt k="mode"><Seg items={[t("settings.mode.windowed"), t("settings.mode.fullscreen"), t("settings.mode.borderless")]} value={mode} onChange={setMode} /></Opt>
              <Opt k="sharpness"><Seg items={["×1", "×2", "×3", "×4"]} value={scale} onChange={setScale} /></Opt>
              <Opt k="screens"><Seg items={[t("settings.screens.sideBySide"), t("settings.screens.stacked"), t("settings.screens.single")]} value={layout} onChange={setLayout} /></Opt>
              <Opt k="smoothing"><Seg items={[t("settings.smoothing.sharp"), t("settings.smoothing.smooth")]} value={smooth} onChange={setSmooth} /></Opt>
              <Opt k="brightness"><div className="slider"><Bar value={0.6} /><em>60 %</em></div></Opt>
              <Opt k="vsync"><Toggle on={vsync} onChange={setVsync} /></Opt>
            </>
          ) : section === "controls" ? (
            <Opt k="buttonIcons"><Seg items={padChoices.map((c) => t(`settings.buttonIcons.choices.${c}`))} value={padChoices.indexOf(pad)}
              onChange={(i) => { setPad(padChoices[i]); setPadChoice(padChoices[i]); }} /></Opt>
          ) : section === "saves" ? <BackupsSection onNote={onNote} />
            : section === "folders" ? <FoldersSection onNote={onNote} />
            : section === "updates" ? <UpdatesSection onNews={onNews} />
            : <p style={{ color: "var(--mute)" }}>{t("settings.comingSoon")}</p>}
        </div>
      </div>
    </>
  );
}
