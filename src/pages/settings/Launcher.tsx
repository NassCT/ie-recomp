// Settings › General: the look and what happens when the game starts. The updates are with the versions, in About (on the
// Multiplayer side, here, with the language of the game's text, which Solo has on the Game page).
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Note } from "../../components/Dialogs";
import { themes, themesOffered, type GameSettings, type OnPlay } from "../../data/source";
import { isAndroidLauncher } from "../../lib/mobile";
import { errorText } from "../../lib/errors";
import { mobileAccountConsent, setMobileAccountConsent, cloudErrorText, type MobileAccountConsent } from "../../lib/cloud";
import { useLauncherSettings } from "../../lib/theme";
import { GameLanguage } from "./Language";
import { Opt, Seg } from "./rows";
import { UpdatesGroup } from "./Updates";

const onPlayChoices: OnPlay[] = ["stay", "minimize", "close"];

/** An opt-in to the official build-time server, never a URL entry or sign-in. */
function MobileAccountOption({ onNote }: { onNote: (n: Note) => void }) {
  const { t } = useTranslation();
  const [consent, setConsent] = useState<MobileAccountConsent | null>(null);
  const [busy, setBusy] = useState(false);
  const claimed = useRef(false);
  useEffect(() => {
    let alive = true;
    mobileAccountConsent().then((c) => { if (alive) setConsent(c); }).catch(() => {});
    return () => { alive = false; };
  }, []);
  if (!consent?.available) return null;
  const choose = async (enable: boolean) => {
    if (claimed.current || enable === consent.enabled) return;
    claimed.current = true; setBusy(true);
    try { setConsent(await setMobileAccountConsent(enable)); }
    catch (e) { onNote({ text: cloudErrorText(e, t), error: true }); }
    finally { claimed.current = false; setBusy(false); }
  };
  return <Opt k="mobileAccount" wide>
    <Seg items={[t("settings.mobileAccount.off"), t("settings.mobileAccount.on")]} value={Number(consent.enabled)} disabled={busy} onChange={(i) => void choose(i === 1)} />
  </Opt>;
}

export function LauncherSection({ g, save, ctr, gameId, multi, onNote, onNews }: {
  multi: boolean; g: GameSettings | null; save: (c: GameSettings) => void; ctr: boolean; gameId?: string; onNote: (n: Note) => void; onNews: () => void;
}) {
  const { t } = useTranslation();
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  const [conf, change] = useLauncherSettings(fail);
  if (!conf) return null;
  return (
    <>
      <Opt k="theme"><Seg items={themes.slice(0, themesOffered ? undefined : 1).map((c) => t(`settings.theme.choices.${c}`))} value={themesOffered ? themes.indexOf(conf.theme ?? "inazuma") : 0} disabled={!themesOffered}
        onChange={(i) => themesOffered && change({ ...conf, theme: themes[i] })} /></Opt>
      {multi && g && <GameLanguage g={g} save={save} ctr={ctr} gameId={gameId} onNote={onNote} />}
      {isAndroidLauncher() ? <Opt k="onPlay" desc={t("mobileFiles.onPlay")}><span className="opt-note">{t("settings.onPlay.choices.stay")}</span></Opt> : <Opt k="onPlay"><Seg items={onPlayChoices.map((c) => t(`settings.onPlay.choices.${c}`))} value={onPlayChoices.indexOf(conf.onPlay)}
        onChange={(i) => change({ ...conf, onPlay: onPlayChoices[i] })} /></Opt>}
      {!multi && isAndroidLauncher() && <MobileAccountOption onNote={onNote} />}
      {multi && <UpdatesGroup conf={conf} change={change} onNews={onNews} />}
    </>
  );
}
