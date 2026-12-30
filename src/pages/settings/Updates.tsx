// The versions installed and published, in Settings › About.
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Note } from "../../components/Dialogs";
import { Sk, Tag, Toggle } from "../../components/ui";
import { launcherSettings, newer, openLink, type LauncherSettings, type UpdateStatus } from "../../data/source";
import { errorText } from "../../lib/errors";
import { useLauncherSettings } from "../../lib/theme";
import { getUpdateStatus, getUpdateStatusForSettings, peekUpdateStatus } from "../../lib/updates";
import { Group } from "./rows";

/** Looking for updates by itself or now, then the versions: two rows, nothing said twice. */
export function UpdatesGroup({ conf, change, onNews }: { conf: LauncherSettings; change: (c: LauncherSettings) => void; onNews: () => void }) {
  const { t, i18n } = useTranslation();
  const { st, checking, checkedAt, check } = useVersions();
  // Installed by a game catalog, it brings the updates; a portable copy never updates itself.
  const managed = st?.managed != null, portable = !managed && !!st?.portable;
  // Inazuma Eleven 3's kit only once it is installed (its first download is on the game's page).
  const shown = (["launcher", "kit", "kit3ds"] as const).flatMap((k) => (st?.[k] && (k !== "kit3ds" || st[k]?.current) ? [{ k, v: st[k]! }] : []));
  const ready = st?.inventoryUnknown ? [] : shown.filter(({ v }) => newer(v));
  const known = shown.length > 0 && shown.some(({ v }) => v.latest) && !st?.error;
  const news = [
    ...ready.map(({ k, v }) => `${t(`update.target.${k}`)} ${t("settings.updates.ready", { version: v.latest })}`),
    ...(known && !ready.length ? [t("update.upToDate")] : []),
    ...(checkedAt && !st?.error ? [t("settings.updates.checked", { time: checkedAt.toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" }) })] : []),
  ].join(" · ");
  return (
    <>
      <Group>{t("settings.updates.group")}</Group>
      {managed && <div className="opt"><div className="tx"><b>{st!.managed ? t("settings.updates.managedBy", { name: st!.managed }) : t("settings.updates.managed")}</b>
        <small>{t("settings.updates.managedHint")}</small></div></div>}
      {portable && <div className="opt"><div className="tx"><b>{t("settings.updates.portable")}</b>
        <small>{t("settings.updates.portableHint")}</small></div>
        <Sk size="sm" icon="globe" onClick={() => openLink("releases").catch(() => {})}>{t("settings.updates.releases")}</Sk></div>}
      {!managed && !portable && (
        <div className="opt" role="group" aria-label={t("settings.checkUpdates.name")}>
          <div className="tx"><b>{t("settings.checkUpdates.name")}</b><small>{t("settings.checkUpdates.desc")}</small>
            {news && <small className={ready.length ? "upd-ready" : undefined} aria-live="polite">{news}</small>}
            {st?.error && <small className="upd-bad">{errorText(st.error, t)}</small>}</div>
          {ready.length > 0 && <Sk size="sm" icon="refresh" on onClick={onNews}>{t("news.update")}</Sk>}
          <Sk size="sm" icon="refresh" disabled={checking || !st} onClick={check}>{checking ? t("settings.updates.checking") : t("update.check")}</Sk>
          <Toggle label={t("settings.checkUpdates.name")} on={conf.checkUpdates} onChange={(v) => change({ ...conf, checkUpdates: v })} />
        </div>
      )}
      <div className="opt"><div className="tx"><b>{t("settings.credits.project")}
        {/* A kit built by hand (IE_RECOMP_DEV_KIT, docs/development.md); its version is in the line below. */}
        {shown.some(({ v }) => v.dev) && <Tag tone="solid" title={t("settings.updates.devKitHint")}>{t("settings.updates.devKit", { version: "" }).trim()}</Tag>}</b>
        <small>{shown.map(({ k, v }) => `${t(`update.target.${k}`)} ${v.current ?? "—"}`).join(" · ")}</small>
        <small>{t("settings.credits.projectText")}</small>
        <small className="path">ierecomp.com · github.com/NassCT/ie-recomp</small></div></div>
    </>
  );
}

/** The same, on its own: it reads and saves the choice. */
export function Updates({ onNote, onNews }: { onNote: (n: Note) => void; onNews: () => void }) {
  const { t } = useTranslation();
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  const [conf, change] = useLauncherSettings(fail);
  return conf && <UpdatesGroup conf={conf} change={change} onNews={onNews} />;
}

/** The versions, and a check asked by hand. */
function useVersions() {
  const [st, setSt] = useState<UpdateStatus | null>(() => peekUpdateStatus());
  const [checking, setChecking] = useState(false);
  const [checkedAt, setCheckedAt] = useState<Date | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; clearTimeout(timer.current); };
  }, []);
  useEffect(() => {
    let alive = true;
    const cached = peekUpdateStatus();
    if (cached) {
      setSt(cached);
      return () => { alive = false; };
    }
    launcherSettings()
      .catch(() => null)
      .then((conf) => getUpdateStatusForSettings(conf))
      .then((s) => { if (alive) setSt(s); })
      .catch(() => {});
    return () => { alive = false; };
  }, []);
  // The check gives visible feedback: a busy label, then the time of the last check.
  const check = () => {
    setChecking(true);
    const start = Date.now();
    getUpdateStatus({ force: true }).then((s) => { if (mounted.current) setSt(s); }).catch(() => {}).finally(() => {
      if (!mounted.current) return;
      clearTimeout(timer.current);
      timer.current = setTimeout(() => {
        if (!mounted.current) return;
        setChecking(false);
        setCheckedAt(new Date());
      }, Math.max(0, 600 - (Date.now() - start)));
    });
  };
  return { st, checking, checkedAt, check };
}
