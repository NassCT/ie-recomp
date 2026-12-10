// The save editor (roadmap 2.3.d): money, inventory and players' levels of an IE2 save, the
// confirmed fields of the engine's docs/modding/IE2-SAVE.md only. Opened from the Saves page; a
// safety copy is made before each change, and the last one can be put back from here.
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { Sk } from "./ui";
import { Icon } from "../icons/Icon";
import { errorText } from "../lib/errors";
import { restoreBackup } from "../data/source";
import { ITEM_MAX, LEVEL_MAX, MONEY_MAX, readSave, writeSave, type SaveEdit, type SaveView } from "../data/saveEdit";
import type { Save } from "../data/types";
import "../styles/save-edit.css";

/** Tells App.tsx to read the saves again (the summary changes with the levels). */
export const SAVES_CHANGED = "ie-saves-changed";

type Tab = "money" | "items" | "team";

/** The button of the Saves page and its window. */
export function SaveEditButton({ save, running, ie1, unchecked }: { save: Save; running: boolean; ie1?: boolean; unchecked?: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  // Greyed for Inazuma Eleven 1 (its format is not known yet): the window says why.
  return (
    <>
      <Sk size="lg" icon="sliders" className={`icon-only${ie1 || unchecked ? " se-off" : ""}`} title={t(ie1 ? "saveEdit.ie1" : unchecked ? "saveEdit.region" : "saveEdit.button")} onClick={() => setOpen(true)} />
      {/* Over the whole window, as the other dialogs of App.tsx (the page's panels are positioned). */}
      {open && createPortal(<>
        <div className="veil" onClick={() => setOpen(false)} />
        <SaveEditor save={save} running={running} onClose={() => setOpen(false)} />
      </>, document.querySelector(".app") ?? document.body)}
    </>
  );
}

const inRange = (v: string, max: number, min = 0) => /^\d+$/.test(v) && +v >= min && +v <= max;

export function SaveEditor({ save, running, onClose }: { save: Save; running: boolean; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const [view, setView] = useState<SaveView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("money");
  // What is typed, as text (checked before saving).
  const [money, setMoney] = useState(""), [friendship, setFriendship] = useState("");
  const [items, setItems] = useState<Record<number, string>>({});
  const [levels, setLevels] = useState<Record<number, string>>({});
  const [adding, setAdding] = useState("");
  const [busy, setBusy] = useState(false);
  const [copy, setCopy] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  // Focus in the dialog: Esc closes it, Enter does not start the game behind it.
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.focus(); }, []);

  const load = () => readSave(save.id).then((v) => {
    setView(v); setError(null);
    setMoney(String(v.money)); setFriendship(String(v.friendship));
    setItems(Object.fromEntries(v.items.map((i) => [i.id, String(i.count)])));
    setLevels(Object.fromEntries(v.players.map((p) => [p.uid, String(p.level)])));
  }).catch((e) => setError(errorText(e, t)));
  useEffect(() => { void load(); }, [save.id]); // eslint-disable-line react-hooks/exhaustive-deps

  const names = useMemo(() => new Map((view?.catalog ?? []).map(([id, name]) => [id, name])), [view]);
  const itemName = (id: number) => view?.items.find((i) => i.id === id)?.name || names.get(id) || t("saveEdit.itemN", { id });

  // The changes, and whether every field is valid.
  const edit: SaveEdit = { items: [], levels: [] };
  let valid = true;
  if (view?.editable) {
    if (!inRange(money, MONEY_MAX) || !inRange(friendship, MONEY_MAX)) valid = false;
    else {
      if (+money !== view.money) edit.money = +money;
      if (+friendship !== view.friendship) edit.friendship = +friendship;
    }
    for (const [id, v] of Object.entries(items)) {
      if (!inRange(v, ITEM_MAX)) { valid = false; continue; }
      if (+v !== (view.items.find((i) => i.id === +id)?.count ?? 0)) edit.items.push([+id, +v]);
    }
    for (const [uid, v] of Object.entries(levels)) {
      if (!inRange(v, LEVEL_MAX, 1)) { valid = false; continue; }
      if (+v !== view.players.find((p) => p.uid === +uid)?.level) edit.levels.push([+uid, +v]);
    }
  }
  const changed = edit.money !== undefined || edit.friendship !== undefined || edit.items.length > 0 || edit.levels.length > 0;

  const apply = () => {
    setBusy(true);
    writeSave(save.id, edit)
      .then((c) => { setCopy(c); setDone(t("saveEdit.saved")); window.dispatchEvent(new Event(SAVES_CHANGED)); return load(); })
      .catch((e) => setError(errorText(e, t)))
      .finally(() => setBusy(false));
  };
  const restore = () => {
    if (!copy) return;
    setBusy(true);
    restoreBackup(copy)
      .then(() => { setCopy(null); setDone(t("saveEdit.restored")); window.dispatchEvent(new Event(SAVES_CHANGED)); return load(); })
      .catch((e) => setError(errorText(e, t)))
      .finally(() => setBusy(false));
  };
  const add = () => {
    const id = +adding;
    if (!adding || id in items) return;
    setItems({ ...items, [id]: "1" });
    setAdding("");
  };

  const locked = running || !view?.editable;
  const field = (v: string, set: (s: string) => void, max: number, min = 0, label?: string) => (
    <input className={`field num${inRange(v, max, min) ? "" : " bad"}`} inputMode="numeric" value={v} disabled={locked} aria-label={label}
      onChange={(e) => { setDone(null); set(e.target.value.trim()); }} />
  );

  return (
    <div ref={box} tabIndex={-1} className="vp modal confirm save-edit" role="dialog" aria-modal="true"
      onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); onClose(); } }}>
      <div className="hd"><h2>{t("saveEdit.title")}</h2><span>{save.name || save.player} · {t("saves.chapterOf", { chapter: save.chapter })}</span></div>
      <div className="bd">
        {running && <p className="se-note warn"><Icon name="info" /> {t("saveEdit.closeGame")}</p>}
        {view?.game === "ie1" && <p className="se-note"><Icon name="lock" /> {t("saveEdit.ie1")}</p>}
        {view?.game !== "ie1" && view?.checked === false && <p className="se-note"><Icon name="lock" /> {t("saveEdit.region")}</p>}
        {view && view.game === "ie2" && !view.named && <p className="se-note"><Icon name="info" /> {t("saveEdit.noCartridge")}</p>}
        {error && <p className="se-note warn"><Icon name="info" /> {error}</p>}
        {view?.game === "ie2" && <>
          <div className="se-tabs">
            {(["money", "items", "team"] as Tab[]).map((k) => <Sk key={k} size="sm" on={tab === k} onClick={() => setTab(k)}>{t(`saveEdit.tabs.${k}`)}</Sk>)}
          </div>
          {tab === "money" && <div className="se-money">
            <label><b>{t("saveEdit.money")}</b><small>{t("saveEdit.moneyHint")}</small>{field(money, setMoney, MONEY_MAX, 0, t("saveEdit.money"))}</label>
            <label><b>{t("saveEdit.friendship")}</b><small>{t("saveEdit.friendshipHint")}</small>{field(friendship, setFriendship, MONEY_MAX, 0, t("saveEdit.friendship"))}</label>
            <p className="hint">{t("saveEdit.moneyMax", { max: MONEY_MAX.toLocaleString(i18n.language) })}</p>
          </div>}
          {tab === "items" && <div className="se-items">
            <div className="se-list">
              {Object.keys(items).map(Number).sort((a, b) => a - b).map((id) => {
                const it = view.items.find((i) => i.id === id);
                return (
                  <div key={id} className="brow">
                    <div className="tx"><b>{itemName(id)}</b><small>{it?.kind ? t(`editor.itemKinds.${it.kind}`, { defaultValue: it.kind }) : ""}{it?.locked ? ` · ${t("saveEdit.lockedItem")}` : ""}</small></div>
                    {it?.locked ? <span className="se-count"><Icon name="lock" /> {it.count}</span>
                      : field(items[id], (v) => setItems({ ...items, [id]: v }), ITEM_MAX, 0, itemName(id))}
                  </div>
                );
              })}
            </div>
            {view.catalog.length > 0 && <div className="se-add">
              <select className="field" value={adding} disabled={locked} onChange={(e) => setAdding(e.target.value)} aria-label={t("saveEdit.addItem")}>
                <option value="">{t("saveEdit.pickItem")}</option>
                {view.catalog.filter(([id]) => !(id in items)).map(([id, name]) => <option key={id} value={id}>{name}</option>)}
              </select>
              <Sk size="sm" disabled={locked || !adding} onClick={add}>{t("saveEdit.addItem")}</Sk>
            </div>}
            <p className="hint">{t("saveEdit.itemsHint", { max: ITEM_MAX })}</p>
          </div>}
          {tab === "team" && <div className="se-team">
            <div className="se-list">
              {[...view.players].sort((a, b) => (a.place || 99) - (b.place || 99)).map((p) => (
                <div key={p.uid} className={`brow${p.place ? "" : " off"}`}>
                  <span className="se-place">{p.place || "–"}</span>
                  <div className="tx"><b>{p.name || t("saveEdit.playerN", { uid: p.uid })}</b><small>{t("saveEdit.xp", { xp: p.xp.toLocaleString(i18n.language) })}{p.place ? "" : ` · ${t("saveEdit.notInTeam")}`}</small></div>
                  <small className="se-lv">{t("saveEdit.level")}</small>
                  {p.editable && view.named ? field(levels[p.uid], (v) => setLevels({ ...levels, [p.uid]: v }), LEVEL_MAX, 1, p.name)
                    : <span className="se-count">{p.level}</span>}
                </div>
              ))}
            </div>
            <p className="hint">{t("saveEdit.levelsHint", { level: view.teamLevel })}</p>
          </div>}
        </>}
        {done && <p className="se-note ok"><Icon name="check" /> {done}</p>}
        <p className="hint">{t("saveEdit.safety")}</p>
      </div>
      <div className="ft">
        {view?.game !== "ie1" && view?.checked !== false && <Sk size="lg" on icon="save" disabled={locked || busy || !valid || !changed} onClick={apply}>{t("saveEdit.apply")}</Sk>}
        {copy && <Sk size="lg" icon="refresh" disabled={running || busy} onClick={restore}>{t("saveEdit.restore")}</Sk>}
        <Sk size="lg" onClick={onClose}>{t("app.close")}</Sk>
      </div>
    </div>
  );
}
