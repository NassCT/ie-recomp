// Settings › Saves and files (Solo only): the backups, the launcher's folders and an old installation.
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk } from "../../components/ui";
import type { Note } from "../../components/Dialogs";
import { backupSettings, folders, importInstall, openFolder, setBackupSettings, type BackupSettings, type BackupUsage, type Folders } from "../../data/source";
import { errorText } from "../../lib/errors";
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

export function SavesSection({ onNote }: { onNote: (n: Note) => void }) {
  const { t, i18n } = useTranslation();
  const android = isAndroidLauncher();
  const [conf, setConf] = useState<BackupSettings | null>(null);
  const [usage, setUsage] = useState<BackupUsage | null>(null);
  const [paths, setPaths] = useState<Folders | null>(null);
  const [importing, setImporting] = useState(false);
  useEffect(() => {
    let alive = true;
    backupSettings().then(([c, u]) => { if (alive) { setConf(c); setUsage(u); } }).catch((e) => { if (alive) onNote({ text: errorText(e, t), error: true }); });
    if (!android) folders().then((x) => { if (alive) setPaths(x); }).catch(() => {});
    return () => { alive = false; };
  }, [onNote, t, android]);
  if (!conf || !usage) return <>{android && <MobileStorage />}</>;
  const fail = (e: unknown) => onNote({ text: errorText(e, t), error: true });
  const change = (c: BackupSettings) => { setConf(c); setBackupSettings(c).then(setUsage).catch(fail); };
  const label = (mb: number) => (mb === -1 ? t("settings.off") : mb === 0 ? t("settings.backups.unlimited") : size(t, mb * 1024 * 1024, i18n.language));
  const max = usage.maxMb * 1024 * 1024;
  const choices = backupChoices(conf);
  const importOld = () => {
    setImporting(true);
    return importInstall().then((r) => {
      if (r) {
        onNote({ text: t("settings.importInstall.done", { ...r }), error: r.failed > 0, durationMs: 12000 });
        return backupSettings().then(([c, u]) => { setConf(c); setUsage(u); }).catch(() => {});
      }
    }).catch(fail).finally(() => setImporting(false));
  };
  const places: ["data" | "shots" | "game" | "artwork" | "cartridge" | "backups" | "logs", string | undefined | null][] = [
    ["data", paths?.data], ["shots", paths?.shots], ["game", paths?.game], ["artwork", paths?.artwork], ["cartridge", paths?.cartridge], ["backups", undefined], ["logs", undefined],
  ];
  return (
    <>
      {android && <MobileStorage />}
      <Group>{t("settings.backups.group")}</Group>
      <Opt k="backups"><Seg items={choices.map(label)} value={choices.indexOf(conf.enabled ? conf.maxMb : -1)}
        onChange={(i) => change(choices[i] === -1 ? { ...conf, enabled: false } : { enabled: true, maxMb: choices[i] })} /></Opt>
      <div className="opt usage">
        <div className="tx"><b>{t("settings.used.name")}</b><small>{t("settings.used.backups", { count: usage.copies })}{!!usage.protectedCopies && ` · ${t("settings.used.protected", { count: usage.protectedCopies })}`}</small></div>
        <div className="usage-bar">
          <Bar value={max ? Math.min(1, usage.bytes / max) : 0} />
          <em>{max ? t("settings.used.ofMax", { used: size(t, usage.bytes, i18n.language), max: label(usage.maxMb) }) : t("settings.used.total", { used: size(t, usage.bytes, i18n.language) })}</em>
        </div>
      </div>
      {!!usage.protectedCopies && <p className="opt-note">{t("settings.used.protectedDetail")}</p>}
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
      <Opt k="importInstall" desc={android ? t("mobileFiles.oldInstall") : undefined}><Sk size="sm" icon="import" disabled={android || importing} onClick={importOld}>{t(importing ? "settings.importInstall.working" : "settings.importInstall.button")}</Sk></Opt>
    </>
  );
}
