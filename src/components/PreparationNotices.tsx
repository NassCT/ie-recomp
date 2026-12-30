// The mobile kit is not downloaded to view licences. The native reader returns
// bounded, verified text by the opaque ID of an entry in the local index.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { isMobileLauncher } from "../data/source";
import { Sk } from "./ui";

type Notice = { id: string; component: string; version: string; license: string; name: string };
type NoticeIndex = { available: boolean; files: Notice[]; missing: string[]; notes: string[] };

export function PreparationNotices() {
  const { t } = useTranslation();
  const key = "settings.preparationNotices.";
  const [mobile, setMobile] = useState(false);
  const [open, setOpen] = useState(false);
  const [index, setIndex] = useState<NoticeIndex | null>(null);
  const [selected, setSelected] = useState("");
  const [text, setText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const generation = useRef(0);
  useEffect(() => {
    let alive = true;
    void isMobileLauncher().then(v => { if (alive) setMobile(v); }).catch(() => {});
    return () => { alive = false; generation.current++; };
  }, []);
  async function toggle() {
    const turn = ++generation.current;
    setOpen(!open); setFailed(false); setText(null); setSelected("");
    setBusy(!open); setIndex(null);
    if (open) return;
    try {
      const result = await invoke<NoticeIndex>("mobile_preparation_notices");
      if (turn === generation.current) setIndex(result);
    } catch { if (turn === generation.current) setFailed(true); }
    finally { if (turn === generation.current) setBusy(false); }
  }
  async function choose(id: string) {
    const turn = ++generation.current;
    setSelected(id); setText(null); setFailed(false); setBusy(!!id);
    if (!id) return;
    try {
      const result = await invoke<{ text: string }>("mobile_preparation_notice", { id });
      if (turn === generation.current) setText(result.text);
    } catch { if (turn === generation.current) setFailed(true); }
    finally { if (turn === generation.current) setBusy(false); }
  }
  if (!mobile) return null;
  return <section className="preparation-notices">
    <div className="opt"><div className="tx"><b>{t(key + "title")}</b><small>{t(key + "description")}</small></div>
      <Sk size="sm" on={open} onClick={() => void toggle()}>{t(key + (open ? "close" : "open"))}</Sk></div>
    {open && <div className="preparation-notice-body" aria-busy={busy}>
      {index?.available && <>
        <label htmlFor="preparation-notice-select">{t(key + "choose", { count: index.files.length })}</label>
        <select id="preparation-notice-select" value={selected} onChange={e => void choose(e.target.value)}>
          <option value="">{t(key + "select")}</option>
          {index.files.map(n => <option key={n.id} value={n.id}>{[n.component, n.version, n.license, n.name].filter(Boolean).join(" · ")}</option>)}
        </select>
        {index.missing.length > 0 && <details><summary>{t(key + "missing")}</summary><ul>{index.missing.map((n, i) => <li key={i}>{n}</li>)}</ul></details>}
        {index.notes.length > 0 && <details><summary>{t(key + "notes")}</summary><ul>{index.notes.map((n, i) => <li key={i}>{n}</li>)}</ul></details>}
      </>}
      {index && !index.available && <p className="opt-note">{t(key + "unavailable")}</p>}
      {busy && <p className="opt-note" role="status">{t(key + "loading")}</p>}
      {failed && <p className="opt-note" role="alert">{t(key + "failed")}</p>}
      {text !== null && <pre tabIndex={0} aria-label={t(key + "text")}>{text}</pre>}
    </div>}
  </section>;
}
