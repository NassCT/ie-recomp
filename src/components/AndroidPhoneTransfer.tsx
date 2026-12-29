// Sends only the selected prepared game. The QR code is a temporary local-network secret:
// it is never kept in settings, logs, the clipboard or an image on disk.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Bar, Sk } from "./ui";
import { useModalClose } from "../lib/nav";
import { errorText } from "../lib/errors";
import { size } from "../lib/format";
import { androidPhoneStart, androidPhoneStatus, androidPhoneClose, type AndroidPhoneTransfer } from "../data/source";
import type { Note } from "./Dialogs";

export function AndroidPhoneTransfer({ onNote }: { onNote: (n: Note) => void }) {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState(false);
  const [transfer, setTransfer] = useState<AndroidPhoneTransfer | null>(null);
  const mounted = useRef(false);
  const id = useRef<number | null>(null);
  const generation = useRef(0);

  const release = () => {
    generation.current++;
    const old = id.current;
    id.current = null;
    if (old !== null) void androidPhoneClose(old).catch(() => {});
  };
  const close = () => {
    release();
    setOpen(false);
    setTransfer(null);
  };
  useModalClose(close, open);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      release();
    };
  }, []);

  const start = () => {
    const current = ++generation.current;
    setOpen(true);
    setTransfer(null);
    void androidPhoneStart().then((next) => {
      // The settings page or this window may have been closed while opening the port.
      if (!mounted.current || generation.current !== current) {
        void androidPhoneClose(next.id).catch(() => {});
        return;
      }
      id.current = next.id;
      setTransfer(next);
    }).catch((e) => {
      if (!mounted.current || generation.current !== current) return;
      close();
      onNote({ text: errorText(e, t), error: true });
    });
  };

  const live = transfer !== null && transfer.phase !== "installed" && transfer.phase !== "expired";
  const activeId = transfer?.id;
  useEffect(() => {
    if (!live || activeId === undefined) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const next = await androidPhoneStatus(activeId);
        if (stopped || id.current !== activeId) return;
        if (!next) {
          setTransfer((old) => old ? { ...old, phase: "expired", qrSvg: null } : null);
          return;
        }
        setTransfer(next);
        if (next.phase === "installed" || next.phase === "expired") return;
      } catch {
        if (stopped || id.current !== activeId) return;
        // Never keep a QR code visible if the launcher cannot check its validity.
        setTransfer((old) => old ? { ...old, phase: "expired", qrSvg: null } : null);
        release();
        return;
      }
      timer = setTimeout(poll, 750);
    };
    void poll();
    return () => { stopped = true; clearTimeout(timer); };
  }, [live, activeId]);

  return <>
    <div className="opt">
      <div className="tx"><b>{t("settings.android.phone.title")}</b>
        <small>{t("settings.android.phone.note")}</small></div>
      <Sk size="sm" icon="phone" disabled={open} onClick={start}>{t("settings.android.phone.send")}</Sk>
    </div>
    {open && <>
      <div className="veil" />
      <div className="vp modal confirm phone-transfer" role="alertdialog" aria-modal="true">
        <div className="hd"><h2>{t("settings.android.phone.title")}</h2></div>
        <div className="bd">
          {!transfer ? <p>{t("settings.android.phone.opening")}</p> : <>
            <p><b>{transfer.title}</b> · {size(t, transfer.size, i18n.language)}</p>
            {transfer.qrSvg && <div className="phone-qr">
              <img src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(transfer.qrSvg)}`}
                alt={t("settings.android.phone.qrAlt")} />
              <p>{t("settings.android.phone.scan")}</p>
              <small>{t("settings.android.phone.secret")}</small>
            </div>}
            <p aria-live="polite">{t(`settings.android.phone.phase.${transfer.phase}`)}</p>
            {(transfer.phase === "sending" || transfer.phase === "checking" || transfer.phase === "installed") &&
              <div className="usage-bar"><Bar value={transfer.size ? transfer.sent / transfer.size : 0} />
                <small>{size(t, transfer.sent, i18n.language)} / {size(t, transfer.size, i18n.language)}</small>
              </div>}
          </>}
        </div>
        <div className="ft"><Sk size="lg" onClick={close}>{t(live ? "settings.android.cancel" : "settings.android.phone.close")}</Sk></div>
      </div>
    </>}
  </>;
}
