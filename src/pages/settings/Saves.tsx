// Settings › Saves and files (Solo only): the backups, the launcher's folders and an old installation.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk } from "../../components/ui";
import type { Note } from "../../components/Dialogs";
import { backupSettings, folders, importInstall, openFolder, setBackupSettings, type BackupSettings, type BackupUsage, type Folders } from "../../data/source";
import { errorText } from "../../lib/errors";
import { requestGate } from "../../lib/accountInputs";
import { isAndroidLauncher } from "../../lib/mobile";
import { size } from "../../lib/format";
import { Group, Opt, Seg } from "./rows";
import { MobileStorage } from "./MobileStorage";
import { RuntimeLayoutAudit } from "./RuntimeLayoutAudit";

/** The possible spaces for backups, in MB; 0 = unlimited (decision 0005). -1: no backups. */
const spaces = [-1, 100, 250, 1024, 0];

/** The choices shown: the usual ones, and the player's own when it is another size (50 MB and
 *  500 MB were offered before 0.1.34). */
export function backupChoices(conf: BackupSettings): number[] {
  const other = conf.enabled && !spaces.includes(conf.maxMb) ? [conf.maxMb] : [];
  return [...spaces.filter((s) => s !== 0), ...other].sort((a, b) => a - b).concat(0);
}

export function SavesSection({ gameCode, gameReady, onNote }: { gameCode: string | null; gameReady: boolean; onNote: (n: Note) => void }) {
  const { t, i18n } = useTranslation();
  const android = isAndroidLauncher();
  const available = !android || (!!gameCode && gameReady);
  const [conf, setConf] = useState<BackupSettings | null>(null);
  const [usage, setUsage] = useState<BackupUsage | null>(null);
  const [paths, setPaths] = useState<Folders | null>(null);
  const [importing, setImporting] = useState(false);
  const [writing, setWriting] = useState(false);
  const [rotationDeferred, setRotationDeferred] = useState(false);
  const [gate] = useState(requestGate);
  const revision = useRef(0);
  const mounted = useRef(false);
  const report = useRef({ onNote, t });
  report.current = { onNote, t };
  const current = (mine: number) => mounted.current && revision.current === mine;
  const fail = (e: unknown) => report.current.onNote({ text: errorText(e, report.current.t), error: true });
  const read = async (mine: number) => {
    const [c, u] = await backupSettings(gameCode);
    if (current(mine)) { setConf(c); setUsage(u); setRotationDeferred(false); }
  };
  useEffect(() => {
    mounted.current = true;
    let alive = true;
    const mine = ++revision.current;
    setConf(null); setUsage(null); setRotationDeferred(false);
    if (available) void read(mine).catch((e) => { if (current(mine)) fail(e); });
    if (!android) folders().then((x) => { if (alive) setPaths(x); }).catch(() => {});
    return () => { alive = false; mounted.current = false; revision.current++; };
  }, [gameCode, available, android]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!available) return <><MobileStorage /><Group>{t("settings.backups.group")}</Group><p className="opt-note">{t("settings.backups.unavailable")}</p></>;
  if (!conf || !usage) return <>{android && <MobileStorage />}</>;
  const change = async (c: BackupSettings) => {
    if (!gate.enter()) return;
    const mine = ++revision.current;
    setWriting(true);
    try {
      // Do not display a quota until the exact original-edition write is acknowledged.
      const ack = await setBackupSettings(c, gameCode);
      if (current(mine)) { setConf(ack.conf); setUsage(ack.usage); setRotationDeferred(ack.rotationDeferred); }
    } catch (e) {
      if (current(mine)) {
        fail(e);
        // An IPC failure may have happened after the settings write. Re-read,
        // never guess whether the proposed value actually became active.
        await read(mine).catch(() => {});
      }
    } finally {
      gate.leave();
      if (current(mine)) setWriting(false);
    }
  };
  const label = (mb: number) => (mb === -1 ? t("settings.off") : mb === 0 ? t("settings.backups.unlimited") : size(t, mb * 1024 * 1024, i18n.language));
  const max = usage.maxMb * 1024 * 1024;
  const choices = backupChoices(conf);
  const importOld = async () => {
    if (!gate.enter()) return;
    const mine = ++revision.current;
    setImporting(true);
    try {
      const r = await importInstall();
      if (r && current(mine)) {
        onNote({ text: t("settings.importInstall.done", { ...r }), error: r.failed > 0, durationMs: 12000 });
        await read(mine).catch(() => {});
      }
    } catch (e) { if (current(mine)) fail(e); }
    finally { gate.leave(); if (current(mine)) setImporting(false); }
  };
  const places: ["data" | "shots" | "game" | "artwork" | "cartridge" | "backups" | "logs", string | undefined | null][] = [
    ["data", paths?.data], ["shots", paths?.shots], ["game", paths?.game], ["artwork", paths?.artwork], ["cartridge", paths?.cartridge], ["backups", undefined], ["logs", undefined],
  ];
  return (
    <>
      {android && <MobileStorage />}
      <Group>{t("settings.backups.group")}</Group>
      <Opt k="backups"><Seg items={choices.map(label)} value={choices.indexOf(conf.enabled ? conf.maxMb : -1)} disabled={writing || importing}
        onChange={(i) => change(choices[i] === -1 ? { ...conf, enabled: false } : { enabled: true, maxMb: choices[i] })} /></Opt>
      <div className="opt usage">
        <div className="tx"><b>{t("settings.used.name")}</b><small>{t("settings.used.backups", { count: usage.copies })}{!!usage.protectedCopies && ` · ${t("settings.used.protected", { count: usage.protectedCopies })}`}</small></div>
        <div className="usage-bar">
          <Bar value={max ? Math.min(1, usage.bytes / max) : 0} />
          <em>{max ? t("settings.used.ofMax", { used: size(t, usage.bytes, i18n.language), max: label(usage.maxMb) }) : t("settings.used.total", { used: size(t, usage.bytes, i18n.language) })}</em>
        </div>
      </div>
      {!!usage.protectedCopies && <p className="opt-note">{t("settings.used.protectedDetail")}</p>}
      {rotationDeferred && <p className="opt-note" role="status">{t("settings.backups.deferred")}</p>}
      <Group>{t("settings.folders.group")}</Group>
      {android ? <Opt k="folders" wide desc={t("mobileFiles.privateDetail")}><p className="opt-note">{t("mobileFiles.exportHint")}</p></Opt> : <Opt k="folders" wide>
        <div className="seg">
          {places.filter(([id, path]) => (id !== "artwork" && id !== "cartridge") || !!path).map(([id, path]) => <Sk key={id} size="sm" icon="folder" title={path ?? undefined} onClick={() => void openFolder(id).catch(fail)}>{t(`settings.folders.${id}`)}</Sk>)}
        </div>
      </Opt>}
      {!android && paths?.layoutStatus && <Opt k="layoutStatus" wide desc={t(`settings.layoutStatus.states.${paths.layoutStatus}.desc`)}>
        <p className="opt-note">{t(`settings.layoutStatus.states.${paths.layoutStatus}.name`)}</p>
      </Opt>}
      {!android && <RuntimeLayoutAudit />}
      <Opt k="importInstall" desc={android ? t("mobileFiles.oldInstall") : undefined}><Sk size="sm" icon="import" disabled={android || importing || writing} onClick={importOld}>{t(importing ? "settings.importInstall.working" : "settings.importInstall.button")}</Sk></Opt>
    </>
  );
}
