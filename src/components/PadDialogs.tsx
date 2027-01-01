// What a controller cannot do in the system's windows, drawn by the launcher: write in a field, choose a file,
// answer a question (lib/fileDialog.ts, lib/nav.ts). Above every other dialog.
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Glyph } from "../icons/Glyph";
import { browseFiles, downloadPath, type FileList } from "../data/source";
import { errorText } from "../lib/errors";
import { setPadDialogs } from "../lib/fileDialog";
import { setFieldOpener, useModalClose, useSheetKeys } from "../lib/nav";
import { usePadStyle } from "../lib/pad";
import { fits, padKeys } from "../lib/padKeys";
import { Confirm, useDialogFocus } from "./Dialogs";
import { Sk } from "./ui";

type Field = HTMLInputElement | HTMLTextAreaElement;
type Asked =
  | { kind: "field"; field: Field }
  | { kind: "files"; title: string; extensions: string[]; folder: boolean; n: number; give: (path: string | null) => void }
  | { kind: "question"; title: string; text: string; ok: string; n: number; give: (yes: boolean) => void };

/** Writes in a field as its keys would: React reads a change made by hand only through the element's own setter. */
function write(field: Field, value: string) {
  const of = field instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(of, "value")!.set!.call(field, value);
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

function Keyboard({ field, onClose }: { field: Field; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const style = usePadStyle();
  const number = field.type === "number" || field.inputMode === "numeric";
  const [value, setValue] = useState(field.value);
  const [mode, setMode] = useState<"letters" | "capitals" | "signs" | "figures">(number ? "figures" : value ? "letters" : "capitals");
  const box = useRef<HTMLDivElement>(null);
  const first = useRef<HTMLElement | null>(null);
  useEffect(() => { first.current = box.current?.querySelector(".pad-row button") ?? null; }, []);
  useDialogFocus(box, true, { initialFocus: first, returnFocus: () => field });
  useModalClose(onClose);
  const put = (next: string) => {
    if (!fits(next, field.maxLength)) return;
    write(field, next);
    // What the page made of it: a number too large is brought back to its limit. « - » alone is no number for the field.
    requestAnimationFrame(() => setValue(field.value || next));
  };
  const untouched = useRef(number);
  const erase = () => put([...value].slice(0, -1).join(""));
  const type = (c: string) => {
    // A number is replaced, like the one selected in a field; a text goes on.
    put(untouched.current ? c : value + c);
    untouched.current = false;
    if (mode === "capitals") setMode("letters");
  };
  const text = useRef<HTMLDivElement>(null);
  useEffect(() => { if (text.current) text.current.scrollLeft = text.current.scrollWidth; }, [value]);
  const space = () => { if (!number) type(" "); };
  useSheetKeys({ x: erase, y: space });
  const rows = useMemo(() => padKeys(i18n.language, mode), [i18n.language, mode]);
  const shown = field.type === "password" ? "•".repeat([...value].length) : value;
  const label = field.getAttribute("aria-label") || field.labels?.[0]?.textContent || field.placeholder;
  return (
    <div ref={box} tabIndex={-1} className="vp modal pad-sheet pad-keyboard" role="dialog" aria-modal="true" aria-label={label || t("padKeys.title")}>
      {label && <div className="pad-label">{label}</div>}
      <div ref={text} className="pad-text" aria-live="polite"><span>{shown || " "}</span><i /></div>
      <div className={`pad-rows ${mode}`}>
        {rows.map((row, i) => <div key={i} className="pad-row">{row.map((c) => <button key={c} type="button" className="chip" onClick={() => type(c)}>{c}</button>)}</div>)}
      </div>
      <div className="pad-acts">
        {!number && <>
          <Sk size="sm" on={mode === "capitals"} onClick={() => setMode(mode === "capitals" ? "letters" : "capitals")}>{t("padKeys.capitals")}</Sk>
          <Sk size="sm" on={mode === "signs"} onClick={() => setMode(mode === "signs" ? "letters" : "signs")}>@ # !</Sk>
          <Sk size="sm" onClick={space}><Glyph b="Y" style={style} /> {t("padKeys.space")}</Sk>
        </>}
        <Sk size="sm" disabled={!value} onClick={erase}><Glyph b="X" style={style} /> {t("padKeys.erase")}</Sk>
        <Sk size="sm" disabled={!value} onClick={() => put("")}>{t("padKeys.clear")}</Sk>
        <Sk size="sm" on icon="check" onClick={onClose}>{t("app.ok")}</Sk>
      </div>
    </div>
  );
}

function Files({ title, extensions, folder, answer }: { title: string; extensions: string[]; folder: boolean; answer: (path: string | null) => void }) {
  const { t } = useTranslation();
  const [at, setAt] = useState<FileList | null>(null);
  const [error, setError] = useState<unknown>(null);
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const asked = useRef(0);
  const go = (path: string | null) => {
    const n = ++asked.current;
    browseFiles(path, extensions).then((l) => { if (n === asked.current) { setAt((was) => was && !l.places.length ? { ...l, places: was.places } : l); setError(null); } }).catch((e) => { if (n === asked.current) setError(e); });
  };
  useEffect(() => { go(null); }, []);
  // The first thing to choose, at each folder: its files before its folders.
  useEffect(() => {
    if (!at) return;
    const el = list.current?.querySelector<HTMLElement>(".file") ?? list.current?.querySelector<HTMLElement>(".folder") ?? list.current?.querySelector<HTMLElement>("button");
    el?.focus({ preventScroll: true });
    if (list.current) list.current.scrollTop = 0;
  }, [at]);
  useDialogFocus(box);
  useModalClose(() => answer(null));
  return (
    <div ref={box} tabIndex={-1} className="vp modal confirm pad-sheet pad-files" role="dialog" aria-modal="true" aria-label={title}>
      <div className="hd"><h2>{title}</h2></div>
      <div className="bd">
        <div className="pad-places">{at?.places.map((p) => <Sk key={p.path} size="sm" icon="folder" on={p.path === at.path} onClick={() => go(p.path)}>{p.name}</Sk>)}</div>
        <p className="pad-path">{at?.path}</p>
        {error != null && <p className="pad-error" role="alert">{errorText(error, t)}</p>}
        <div className="pad-list" ref={list}>
          {at?.parent && <button type="button" className="mi" onClick={() => go(at.parent!)}><LineIcon name="prev" /><div className="tx"><b>{t("padFiles.up")}</b></div></button>}
          {at?.files.map((f) => <button key={f.path} type="button" className="mi file" onClick={() => answer(f.path)}><Icon name="cart" /><div className="tx"><b>{f.name}</b></div></button>)}
          {at?.folders.map((f) => <button key={f.path} type="button" className="mi folder" onClick={() => go(f.path)}><Icon name="folder" /><div className="tx"><b>{f.name}</b></div></button>)}
          {at && !folder && !at.files.length && <p className="hint">{t("padFiles.none", { kinds: extensions.map((e) => `.${e}`).join(", ") })}</p>}
        </div>
      </div>
      <div className="ft">
        {folder && <Sk size="lg" on disabled={!at} onClick={() => at && answer(at.path)}>{t("padFiles.here")}</Sk>}
        <Sk size="lg" onClick={() => answer(null)}>{t("app.cancel")}</Sk>
      </div>
    </div>
  );
}

export function PadDialogs() {
  const { t } = useTranslation();
  const [asked, setAsked] = useState<Asked | null>(null);
  const count = useRef(0);
  const names = useRef(t);
  names.current = t;
  useEffect(() => {
    // One at a time: the one it replaces is answered, as if closed.
    const ask = (next: Asked) => setAsked((was) => {
      if (was?.kind === "files") was.give(null);
      else if (was?.kind === "question") was.give(false);
      return next;
    });
    setFieldOpener((field) => ask({ kind: "field", field }));
    const question = (title: string, text: string, ok: string) => new Promise<boolean>((give) => ask({ kind: "question", n: ++count.current, title, text, ok, give }));
    setPadDialogs({
      open: (o) => new Promise((give) => ask({
        kind: "files", n: ++count.current, title: o.filters?.[0]?.name ?? names.current("padFiles.folder"), folder: !!o.directory,
        extensions: o.filters?.flatMap((f) => f.extensions) ?? [], give,
      })),
      save: async (o) => {
        const path = await downloadPath(o.defaultPath ?? "IE Recomp");
        return await question(names.current("padFiles.saveTitle"), names.current("padFiles.saveText", { path }), names.current("padFiles.save")) ? path : null;
      },
      confirm: (text, o) => question(o.title ?? "IE Recomp", text, o.okLabel ?? names.current("app.ok")),
    });
    return () => { setFieldOpener(null); setPadDialogs(null); };
  }, []);
  if (!asked) return null;
  return createPortal(
    <div className="pad-layer">
      <div className="veil" />
      {asked.kind === "field" ? <Keyboard field={asked.field} onClose={() => setAsked(null)} />
        : asked.kind === "files" ? <Files key={asked.n} {...asked} answer={(path) => { setAsked(null); asked.give(path); }} />
        : <Confirm safe title={asked.title} text={asked.text} ok={asked.ok} key={asked.n} onOk={() => { setAsked(null); asked.give(true); }} onCancel={() => { setAsked(null); asked.give(false); }} />}
    </div>,
    document.querySelector(".app") ?? document.body,
  );
}
