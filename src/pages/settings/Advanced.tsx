// Settings › Advanced: when something goes wrong (decision 0008), and the question asked before
// using another version's save.
import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { MobileCartridgeAction, type MobileCartridgeLink } from "../../components/MobileCartridge";
import { Confirm, type Note } from "../../components/Dialogs";
import { Sk, Toggle } from "../../components/ui";
import { isAndroidLauncher } from "../../lib/mobile";
import { errorText } from "../../lib/errors";
import { usePageKeys } from "../../lib/nav";
import { useLauncherSettings } from "../../lib/theme";
import { Opt } from "./rows";

export function AdvancedSection({ onNote, onRebuild, onLogs, hasGame, multi = false, cartridgeLink, ctr = false }: {
  onNote: (n: Note) => void; onRebuild: () => Promise<void>; onLogs: () => void; hasGame: boolean; multi?: boolean; cartridgeLink?: MobileCartridgeLink; ctr?: boolean;
}) {
  const { t } = useTranslation();
  const android = isAndroidLauncher();
  const [asking, setAsking] = useState(false);
  usePageKeys({ back: () => { if (!asking) return false; setAsking(false); return true; } });
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  const [conf, change] = useLauncherSettings(fail);
  if (!conf) return null;
  return (
    <>
      {hasGame && <Opt k="rebuild" desc={android ? t(ctr ? "mobileFiles.rebuild3ds" : "mobileFiles.rebuild") : undefined}><Sk size="sm" icon="refresh" disabled={android && ctr} onClick={() => setAsking(true)}>{t("settings.rebuild.button")}</Sk></Opt>}
      {cartridgeLink && <MobileCartridgeAction {...cartridgeLink} />}
      <Opt k="gameLogs"><Sk size="sm" icon="news" onClick={onLogs}>{t("settings.gameLogs.button")}</Sk></Opt>
      <Opt k="diagnostic"><Toggle on={conf.diagnostic} onChange={(v) => change({ ...conf, diagnostic: v })} /></Opt>
      {!multi && <Opt k="warnOtherVersion"><Toggle on={conf.warnOtherVersion !== false} onChange={(v) => change({ ...conf, warnOtherVersion: v })} /></Opt>}
      <p className="opt-note">{t("settings.advancedNote")}</p>
      {asking && <>
        <div className="veil" onClick={() => setAsking(false)} />
        <Confirm title={t("settings.rebuild.title")} text={t(android ? "mobileFiles.rebuild" : "settings.rebuild.text")} ok={t("settings.rebuild.ok")} onCancel={() => setAsking(false)}
          onOk={() => { setAsking(false); onRebuild().catch(fail); }} />
      </>}
    </>
  );
}
