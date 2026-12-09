import { useState, type HTMLAttributes, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Empty, Sk } from "../components/ui";
import { Confirm, type Note } from "../components/Dialogs";
import { LineIcon } from "../icons/Icon";
import { Art } from "../lib/art";
import { ago } from "../lib/format";
import { errorText } from "../lib/errors";
import { usePageKeys } from "../lib/nav";
import { deleteShot, openFolder } from "../data/source";
import type { Shot } from "../data/types";

/** A screenshot as a picture: the real file, or an illustration in the browser's examples. */
function Picture({ shot, className, children, ...rest }: { shot: Shot; className: string; children?: ReactNode } & HTMLAttributes<HTMLElement>) {
  return shot.src
    ? <i className={`${className} real`} style={{ backgroundImage: `url("${shot.src}")` }} {...rest}>{children}</i>
    : <Art id={shot.art ?? ""} className={className} {...rest}>{children}</Art>;
}

/** The screenshots taken in game (F12), most recent first. They are not tied to any save.
 *  A double click (or A) shows one large; Delete (Y) sets it aside after a confirmation. */
export function Gallery({ shots, onChanged, onNote }: { shots: Shot[]; onChanged: () => void; onNote: (n: Note) => void }) {
  const { t, i18n } = useTranslation();
  const [sel, setSel] = useState(shots[0]?.id);
  const [large, setLarge] = useState(false);
  const [asking, setAsking] = useState(false);
  const shot = shots.find((s) => s.id === sel);
  const time = (iso: string) => `${ago(t, iso, i18n.language)} · ${new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit" }).format(new Date(iso))}`;
  usePageKeys(shot ? {
    a: () => setLarge(true),
    y: () => setAsking(true),
    back: () => { if (!large && !asking) return false; setLarge(false); setAsking(false); return true; },
  } : {});
  const remove = () => {
    setAsking(false);
    setLarge(false);
    if (shot) deleteShot(shot.id).then(() => { onNote({ text: t("gallery.deleted") }); onChanged(); }).catch((e) => onNote({ text: errorText(e, t), error: true }));
  };
  return (
    <>
      <div className="ttl"><h1>{t("gallery.title")}</h1><span>{t("gallery.count", { count: shots.length })}</span></div>
      <div className="tools">
        {shot && <Sk size="sm" icon="trash" onClick={() => setAsking(true)}>{t("gallery.delete")}</Sk>}
        <Sk size="sm" icon="folder" onClick={() => openFolder("shots")}>{t("gallery.folder")}</Sk>
      </div>
      {shots.length === 0 ? (
        <div className="page"><Empty icon="image" title={t("empty.shotsTitle")} text={t("empty.shots")} /></div>
      ) : (
        <div className="page gallery">
          {shots.map((s) => (
            <Picture key={s.id} shot={s} className={`shot${s.id === sel ? " on" : ""}`} role="button" tabIndex={0}
              onClick={() => setSel(s.id)} onFocus={() => setSel(s.id)} onDoubleClick={() => { setSel(s.id); setLarge(true); }}>
              <span>{time(s.taken)}</span>
            </Picture>
          ))}
        </div>
      )}
      {large && shot && <>
        <div className="veil" onClick={() => setLarge(false)} />
        <div className="vp modal shot-view" role="dialog" aria-modal="true">
          <div className="hd"><h2>{t("gallery.title")}</h2><span>{time(shot.taken)}</span>
            <button className="sk icb" title={t("app.close")} onClick={() => setLarge(false)}><LineIcon name="x" /></button></div>
          <Picture shot={shot} className="shot-big" />
        </div>
      </>}
      {asking && shot && <>
        <div className="veil" onClick={() => setAsking(false)} />
        <Confirm danger title={t("gallery.deleteTitle")} text={t("gallery.deleteText")} ok={t("gallery.delete")} onOk={remove} onCancel={() => setAsking(false)} />
      </>}
    </>
  );
}
