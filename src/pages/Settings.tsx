import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk, Toggle } from "../components/ui";
import type { FilledName } from "../icons/Icon";
import { getPadChoice, padChoices, setPadChoice, takeGameChoice } from "../lib/pad";
import { Binder } from "../components/Binder";
import { size } from "../lib/format";
import type { Note } from "../components/Dialogs";
import { errorText } from "../lib/errors";
import { languages, setLanguage } from "../i18n";
import { newer, updateStatus, type UpdateStatus, backupSettings, folders, importInstall, openFolder, setBackupSettings, type BackupSettings, type BackupUsage, type Folders, gameSettings, setGameSettings, type GameSettings, loadMods, setTranslation } from "../data/source";
import type { Mod } from "../data/types";

// The game's own settings (display, sound, fast-forward, rewind, notifications) are in its pause
// menu, where they apply right away. The controls are in both: the binder below and the pause
// menu read and write the same [keyboard] and [gamepad] of the game's settings file.
const sections: [string, FilledName][] = [
  ["controls", "pad"], ["saves", "save"], ["language", "globe"], ["updates", "refresh"], ["folders", "folder"], ["about", "info"],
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
/** The kit comes from IE_RECOMP_DEV_KIT (a kit built by hand, docs/development.md). */
function DevKitBadge({ version }: { version?: string | null }) {
  const { t } = useTranslation();
  return <i className="badge" title={t("settings.updates.devKitHint")}>{t("settings.updates.devKit", { version: version ?? "—" }).toUpperCase()}</i>;
}

function UpdatesSection({ onNews }: { onNews: () => void }) {
  const { t } = useTranslation();
  const [st, setSt] = useState<UpdateStatus | null>(null);
  const [checking, setChecking] = useState(false);
  const [checkedAt, setCheckedAt] = useState<string | null>(null);
  const load = () => updateStatus().then(setSt).catch(() => {});
  useEffect(() => { load(); }, []);
  // The check gives visible feedback: a busy label, then the time of the last check.
  const check = () => {
    setChecking(true);
    const start = Date.now();
    updateStatus().then(setSt).catch(() => {}).finally(() => {
      setTimeout(() => {
        setChecking(false);
        setCheckedAt(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
      }, Math.max(0, 600 - (Date.now() - start)));
    });
  };
  if (!st) return null;
  const line = (k: "launcher" | "kit") => {
    const v = st[k];
    return (
      <div className="opt"><div className="tx"><b>{t(`update.target.${k}`)}{v.dev && <DevKitBadge version={v.current} />}</b>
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
      <div className="opt"><div className="tx"><b>{t("settings.updates.check")}</b><small>{checkedAt ? t("settings.updates.checked", { time: checkedAt }) : t("settings.updates.source")}</small></div>
        <Sk size="sm" icon="refresh" disabled={checking} onClick={check}>{checking ? t("settings.updates.checking") : t("update.check")}</Sk></div>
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

/** The settings the search finds: page, translation key (settings.<key>.name), icon. */
export const searchableSettings: [string, string, FilledName][] = [
  ["controls", "buttonIcons", "pad"],
  ["controls", "binder", "pad"],
  ...["backups", "space", "states", "backupsFolder"].map((k): [string, string, FilledName] => ["saves", k, "save"]),
  ["language", "language", "globe"],
  ["language", "gameText", "globe"],
  ...["data", "shots", "game", "importInstall"].map((k): [string, string, FilledName] => ["folders", k, "folder"]),
  ["about", "discord", "info"],
];

export function Settings({ open, onNote, onNews }: { open?: string; onNote: (n: Note) => void; onNews: () => void }) {
  const { t, i18n } = useTranslation();
  // The section may come from the address (#settings/controls), handy for screenshots.
  const [section, setSection] = useState(() => { const h = open ?? location.hash.split("/")[1]; return sections.some(([id]) => id === h) ? h : "controls"; });
  const [pad, setPad] = useState(getPadChoice);
  const [g, setG] = useState<GameSettings | null>(null);
  const [ver, setVer] = useState<{ launcher?: string | null; kit?: string | null; dev?: boolean }>({});
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  useEffect(() => { gameSettings().then((s) => { setG(s); takeGameChoice(s["ui.button_icons"]); setPad(getPadChoice()); }).catch(fail); updateStatus().then((s) => setVer({ launcher: s.launcher.current, kit: s.kit.current, dev: s.kit.dev })).catch(() => {}); }, [fail]);
  const save = (changes: GameSettings) => { setG((old) => old && { ...old, ...changes }); setGameSettings(changes).then(setG).catch(fail); };
  const toggle = (id: string) => <Toggle on={g?.[id] === "true"} onChange={(v) => save({ [id]: String(v) })} />;
  const langs = languages();
  // The translation mods (4.2.b): the game's text in one of them, or the cartridge's.
  const [mods, setMods] = useState<Mod[]>([]);
  useEffect(() => { if (section === "language") loadMods().then(setMods).catch(fail); }, [section, fail]);
  const translations = mods.filter((m) => m.language);
  const textIndex = translations.findIndex((m) => m.enabled) + 1;
  const pickText = (i: number) => {
    const id = i ? translations[i - 1].id : null;
    setMods((all) => all.map((m) => (m.language ? { ...m, enabled: m.id === id } : m)));
    setTranslation(id).catch(fail);
  };

  let body: ReactNode = null;
  if (section === "saves") body = <BackupsSection onNote={onNote} />;
  else if (section === "folders") body = <FoldersSection onNote={onNote} />;
  else if (section === "updates") body = <UpdatesSection onNews={onNews} />;
  else if (section === "language") body = (
    <>
      <Opt k="language"><Seg items={langs.map((l) => (l.done < 100 ? `${l.name} ${l.done} %` : l.name))}
        value={langs.findIndex((l) => l.code === i18n.language)} onChange={(i) => setLanguage(langs[i].code)} /></Opt>
      <p className="opt-note">{t("settings.language.note")}</p>
      <Opt k="gameText"><Seg items={[t("settings.gameText.cartridge"), ...translations.map((m) => `${m.name} (${m.language})`)]} value={textIndex} onChange={pickText} /></Opt>
      <p className="opt-note">{translations.length ? t("settings.gameText.note") : t("settings.gameText.none")}</p>
    </>
  );
  else if (section === "controls") body = (
    <>
      <Opt k="buttonIcons"><Seg items={padChoices.map((c) => t(`settings.buttonIcons.choices.${c}`))} value={padChoices.indexOf(pad)}
        onChange={(i) => { setPad(padChoices[i]); setPadChoice(padChoices[i]); }} /></Opt>
      <p className="opt-note">{t("settings.inGameNote")}</p>
      {g && <Binder settings={g} onChange={save} />}
    </>
  );
  else if (section === "about") body = (
    <>
      <div className="opt"><div className="tx"><b>{t("settings.about.versions")}{ver.dev && <DevKitBadge version={ver.kit} />}</b><small>{t("settings.about.versionsValue", { launcher: ver.launcher ?? "—", kit: ver.kit ?? "—" })}</small></div></div>
      <div className="opt"><div className="tx"><b>{t("settings.about.source")}</b><small className="path">github.com/NassCT/ie-recomp</small></div></div>
      {g && <Opt k="discord">{toggle("ui.discord_presence")}</Opt>}
      <p className="opt-note">{t("settings.about.legal")}</p>
    </>
  );

  return (
    <>
      <div className="ttl"><h1>{t("settings.title")}</h1><span>{t("settings.subtitle")}</span></div>
      <div className="tools" />
      <div className="page settings">
        <div className="side-menu">
          {sections.map(([id, icon]) => <Sk key={id} icon={icon} on={section === id} onClick={() => setSection(id)}>{t(`settings.sections.${id}`)}</Sk>)}
        </div>
        <div className="vp opts">
          <div className="vt">{t(`settings.sections.${section}`)}</div>
          {body}
        </div>
      </div>
    </>
  );
}
