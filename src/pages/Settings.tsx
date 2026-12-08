import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk, Toggle } from "../components/ui";
import type { FilledName } from "../icons/Icon";
import { getPadChoice, padChoices, setPadChoice } from "../lib/pad";
import { size } from "../lib/format";
import type { Note } from "../components/Dialogs";
import { errorText } from "../lib/errors";
import { languages, setLanguage } from "../i18n";
import { newer, updateStatus, type UpdateStatus, backupSettings, folders, importInstall, openFolder, setBackupSettings, type BackupSettings, type BackupUsage, type Folders, gameSettings, setGameSettings, gameSettingsDefaults, type GameSettings, loadMods, setTranslation } from "../data/source";
import type { Mod } from "../data/types";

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

/** Which game settings each page shows (Reset puts these back to the game's defaults). */
const pageKeys: Record<string, string[]> = {
  display: ["video.fullscreen", "video.wide_layout", "video.wide_side", "video.resolution_3d", "video.filter", "video.interpolate_3d", "video.smooth_textures",
    "ui.achievement_popups", "video.window_scale", "video.integer_scale", "video.post_aa", "video.upscaler", "video.api"],
  sound: ["audio.volume"],
  controls: ["game.fast_forward_speed", "game.rewind", "game.rewind_seconds"],
  about: ["ui.discord_presence"],
};
const onWindows = navigator.userAgent.includes("Windows");

/** A whole-number slider drawn like the bars, with its value; saved when let go. */
function Slider({ value, min, max, onChange }: { value: number; min: number; max: number; onChange: (v: number) => void }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  return (
    <div className="slider">
      <div className="range"><Bar value={(v - min) / (max - min)} /><b className="knob" style={{ left: `${(100 * (v - min)) / (max - min)}%` }} />
        <input type="range" min={min} max={max} value={v} onChange={(e) => setV(+e.target.value)}
          onPointerUp={() => onChange(v)} onKeyUp={() => onChange(v)} onBlur={() => v !== value && onChange(v)} /></div>
      <em>{v} %</em>
    </div>
  );
}

/** A choice among values of the game's settings, shown with these labels. */
function Pick({ values, labels, value, onChange }: { values: string[]; labels?: string[]; value: string; onChange: (v: string) => void }) {
  return <Seg items={labels ?? values} value={values.indexOf(value)} onChange={(i) => onChange(values[i])} />;
}

/** The settings the search finds: page, translation key (settings.<key>.name), icon. */
export const searchableSettings: [string, string, FilledName][] = [
  ...["mode", "screens", "side", "sharpness", "smoothing", "interpolate", "textures", "popups", "advanced", "windowScale", "integerScale", "api", "antialiasing", "upscaler"].map((k): [string, string, FilledName] => ["display", k, "monitor"]),
  ["sound", "volume", "speaker"],
  ...["buttonIcons", "fastForward", "rewind", "rewindSeconds"].map((k): [string, string, FilledName] => ["controls", k, "pad"]),
  ...["backups", "space", "states", "backupsFolder"].map((k): [string, string, FilledName] => ["saves", k, "save"]),
  ["language", "language", "globe"],
  ["language", "gameText", "globe"],
  ...["data", "shots", "game", "importInstall"].map((k): [string, string, FilledName] => ["folders", k, "folder"]),
  ["about", "discord", "info"],
];

export function Settings({ open, onNote, onNews }: { open?: string; onNote: (n: Note) => void; onNews: () => void }) {
  const { t, i18n } = useTranslation();
  // The section may come from the address (#settings/controls), handy for screenshots.
  const [section, setSection] = useState(() => { const h = open ?? location.hash.split("/")[1]; return sections.some(([id]) => id === h) ? h : "display"; });
  const [pad, setPad] = useState(getPadChoice);
  const [g, setG] = useState<GameSettings | null>(null);
  const [ver, setVer] = useState<{ launcher?: string | null; kit?: string | null; dev?: boolean }>({});
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  useEffect(() => { gameSettings().then(setG).catch(fail); updateStatus().then((s) => setVer({ launcher: s.launcher.current, kit: s.kit.current, dev: s.kit.dev })).catch(() => {}); }, [fail]);
  const save = (changes: GameSettings) => { setG((old) => old && { ...old, ...changes }); setGameSettings(changes).then(setG).catch(fail); };
  const set = (id: string) => (v: string) => save({ [id]: v });
  const on = (id: string) => g?.[id] === "true";
  const toggle = (id: string) => <Toggle on={on(id)} onChange={(v) => save({ [id]: String(v) })} />;
  const reset = () => { const ids = pageKeys[section]; if (ids) gameSettingsDefaults(ids).then(save).catch(fail); };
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
  else if (!g) body = null;
  else if (section === "display") body = (
    <>
      <Opt k="mode"><Pick values={["false", "true"]} labels={[t("settings.mode.windowed"), t("settings.mode.fullscreen")]} value={g["video.fullscreen"]} onChange={set("video.fullscreen")} /></Opt>
      <Opt k="screens"><Pick values={["true", "false"]} labels={[t("settings.screens.wide"), t("settings.screens.stacked")]} value={g["video.wide_layout"]} onChange={set("video.wide_layout")} /></Opt>
      {on("video.wide_layout") && <Opt k="side"><Pick values={["left", "right"]} labels={[t("settings.side.left"), t("settings.side.right")]} value={g["video.wide_side"]} onChange={set("video.wide_side")} /></Opt>}
      <Opt k="sharpness"><Pick values={["1", "2", "3", "4", "6", "8"]} labels={["×1", "×2", "×3", "×4", "×6", "×8"]} value={g["video.resolution_3d"]} onChange={set("video.resolution_3d")} /></Opt>
      <Opt k="smoothing"><Pick values={["nearest", "linear", "sharp", "lcd"]} labels={["nearest", "linear", "sharp", "lcd"].map((f) => t(`settings.smoothing.${f}`))} value={g["video.filter"]} onChange={set("video.filter")} /></Opt>
      <Opt k="interpolate">{toggle("video.interpolate_3d")}</Opt>
      <Opt k="textures">{toggle("video.smooth_textures")}</Opt>
      <Opt k="popups">{toggle("ui.achievement_popups")}</Opt>
      <Opt k="advanced">{toggle("ui.video_advanced")}</Opt>
      {on("ui.video_advanced") && (
        <>
          {!on("video.wide_layout") && <Opt k="windowScale"><Pick values={["1", "2", "3", "4"]} labels={["×1", "×2", "×3", "×4"]} value={g["video.window_scale"]} onChange={set("video.window_scale")} /></Opt>}
          {!on("video.wide_layout") && <Opt k="integerScale">{toggle("video.integer_scale")}</Opt>}
          <Opt k="api"><Pick values={onWindows ? ["auto", "d3d11", "d3d12", "vulkan", "opengl"] : ["auto", "vulkan", "opengl"]}
            labels={(onWindows ? ["auto", "d3d11", "d3d12", "vulkan", "opengl"] : ["auto", "vulkan", "opengl"]).map((a) => t(`settings.api.${a}`))} value={g["video.api"]} onChange={set("video.api")} /></Opt>
          <Opt k="antialiasing"><Pick values={["off", "fxaa", "smaa"]} labels={[t("settings.off"), "FXAA", "SMAA"]} value={g["video.post_aa"]} onChange={set("video.post_aa")} /></Opt>
          <Opt k="upscaler"><Pick values={["off", "fsr1"]} labels={[t("settings.off"), "FSR 1"]} value={g["video.upscaler"]} onChange={set("video.upscaler")} /></Opt>
        </>
      )}
    </>
  );
  else if (section === "sound") body = (
    <Opt k="volume"><Slider value={+g["audio.volume"]} min={0} max={100} onChange={(v) => save({ "audio.volume": String(v) })} /></Opt>
  );
  else if (section === "controls") body = (
    <>
      <Opt k="buttonIcons"><Seg items={padChoices.map((c) => t(`settings.buttonIcons.choices.${c}`))} value={padChoices.indexOf(pad)}
        onChange={(i) => { setPad(padChoices[i]); setPadChoice(padChoices[i]); }} /></Opt>
      <Opt k="fastForward"><Pick values={["2", "3", "4", "6", "8", "10"]} labels={["2", "3", "4", "6", "8", "10"].map((n) => `×${n}`)} value={g["game.fast_forward_speed"]} onChange={set("game.fast_forward_speed")} /></Opt>
      <Opt k="rewind">{toggle("game.rewind")}</Opt>
      {on("game.rewind") && <Opt k="rewindSeconds"><Pick values={["10", "30", "60", "120"]} labels={["10", "30", "60", "120"].map((n) => t("settings.seconds", { n }))} value={g["game.rewind_seconds"]} onChange={set("game.rewind_seconds")} /></Opt>}
      <p className="opt-note">{t("settings.keysNote")}</p>
    </>
  );
  else if (section === "about") body = (
    <>
      <div className="opt"><div className="tx"><b>{t("settings.about.versions")}{ver.dev && <DevKitBadge version={ver.kit} />}</b><small>{t("settings.about.versionsValue", { launcher: ver.launcher ?? "—", kit: ver.kit ?? "—" })}</small></div></div>
      <div className="opt"><div className="tx"><b>{t("settings.about.source")}</b><small className="path">github.com/NassCT/ie-recomp</small></div></div>
      <Opt k="discord">{toggle("ui.discord_presence")}</Opt>
      <p className="opt-note">{t("settings.about.legal")}</p>
    </>
  );

  return (
    <>
      <div className="ttl"><h1>{t("settings.title")}</h1><span>{t("settings.subtitle")}</span></div>
      <div className="tools">{pageKeys[section] && <Sk size="sm" icon="refresh" onClick={reset}>{t("settings.reset")}</Sk>}</div>
      <div className="page settings">
        <div className="side-menu">
          {sections.map(([id, icon]) => <Sk key={id} icon={icon} on={section === id} onClick={() => setSection(id)}>{t(`settings.sections.${id}`)}</Sk>)}
        </div>
        <div className="vp opts">
          <div className="vt">{t(`settings.sections.${section}`)}</div>
          {body}
          {pageKeys[section] && <p className="opt-note">{t("settings.atNextLaunch")}</p>}
        </div>
      </div>
    </>
  );
}
