// The QR code that sends the Android modules made on this PC to a phone (Settings › Android;
// src-tauri/src/phone_send.rs): same Wi-Fi, no server. The code is the key to the player's games,
// so it lives as long as this window: closing it closes the door.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { useDialogFocus } from "./Dialogs";
import { Bar, Sk } from "./ui";
import { useModalClose } from "../lib/nav";
import { onPhoneOffer, phoneOfferClose, phoneOfferLive, phoneOfferOpen, type PhoneOffer as Offer } from "../data/source";

export function PhoneOffer({ onClose, onFail }: { onClose: () => void; onFail: (e: unknown) => void }) {
  const { t } = useTranslation();
  const [offer, setOffer] = useState<Offer | null>(null);
  const [connected, setConnected] = useState(false);
  const [over, setOver] = useState(false);
  const [state, setState] = useState<Record<string, { percent: number; installed: boolean }>>({});
  const fail = useRef(onFail);
  fail.current = onFail;
  useModalClose(onClose);
  const box = useRef<HTMLDivElement>(null);
  useDialogFocus(box, true);

  useEffect(() => {
    let closed = false, stop = () => {}, timer = 0, id = 0;
    const watch = async () => {
      if (closed) return;
      if (!(await phoneOfferLive(id).catch(() => false))) { if (!closed) setOver(true); return; }
      timer = window.setTimeout(watch, 3000);
    };
    const opened = (async () => {
      const off = await onPhoneOffer((e) => {
        if (closed || e.id !== id) return;
        setConnected(true);
        if (e.file) setState((s) => ({ ...s, [e.file]: { percent: e.percent, installed: e.kind === "installed" || !!s[e.file]?.installed } }));
      });
      if (closed) { off(); return; }
      stop = off;
      const o = await phoneOfferOpen();
      id = o.id;
      if (closed) return;
      setOffer(o);
      timer = window.setTimeout(watch, 3000);
    })().catch((e) => { if (!closed) fail.current(e); });
    // Closed while it was opening: the door is shut once it is open.
    return () => { closed = true; stop(); window.clearTimeout(timer); void opened.then(() => (id ? phoneOfferClose(id) : undefined)).catch(() => {}); };
  }, []);

  const done = !!offer && offer.modules.every((m) => state[m.file]?.installed);
  // On the body: the Settings panel would cut it.
  return createPortal(
    <>
      <div className="veil" />
      <div className="vp modal confirm phone-offer" ref={box} tabIndex={-1} role="dialog" aria-modal="true" aria-labelledby="phone-offer-title">
        <div className="hd"><h2 id="phone-offer-title">{t("settings.android.offer.title")}</h2></div>
        <div className="bd">
          <p role="status">{done ? t("settings.android.offer.done") : over ? t("settings.android.offer.over")
            : connected ? t("settings.android.offer.connected") : t("settings.android.offer.intro")}</p>
          {!connected && !over && <div className="qr">{offer && <img alt={t("settings.android.offer.code")} src={`data:image/svg+xml;utf8,${encodeURIComponent(offer.svg)}`} />}</div>}
          {offer?.modules.map((m) => (
            <div className="phone-module" key={m.file}>
              <b>{m.title}</b>
              {connected && <><Bar value={(state[m.file]?.percent ?? 0) / 100} /><small>{state[m.file]?.installed ? t("settings.android.offer.installed") : `${state[m.file]?.percent ?? 0} %`}</small></>}
            </div>
          ))}
          {!connected && !over && offer && <p className="phone-secret">{t("settings.android.offer.secret", { count: offer.minutes })}</p>}
        </div>
        <div className="ft"><Sk size="lg" onClick={onClose}>{t("settings.android.offer.close")}</Sk></div>
      </div>
    </>,
    document.querySelector(".app") ?? document.body);
}
