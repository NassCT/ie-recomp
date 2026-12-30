// Search (Ctrl K): one box to reach a page, a setting, a save, a mod or an action. Type to
// filter (every word must match, accents and capitals ignored), ↑ ↓ to choose, Enter to go,
// Esc to close.
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon, type FilledName } from "../icons/Icon";
import { Face } from "./game";
import type { Element } from "../data/types";
import { useModalClose } from "../lib/nav";
import { filterItems, searchSelection, type SearchableItem } from "../lib/search";

import { useDialogFocus } from "./Dialogs";

export { filterItems };
export type SearchItem = SearchableItem & { icon: FilledName; /** A player, shown by their face. */ face?: { uid: number; element: Element }; run: () => void };

export function Search({ items, onClose }: { items: SearchItem[]; onClose: () => void }) {
  const { t } = useTranslation();
  useModalClose(onClose);
  const [query, setQuery] = useState("");
  const [sel, setSel] = useState(0);
  const list = useMemo(() => filterItems(items, query), [items, query]);
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const results = useRef<HTMLDivElement>(null);
  const selected = searchSelection(sel, list.length);
  const resultId = useId();
  const optionId = (i: number) => `${resultId}-${i}`;
  useDialogFocus(box, true, { initialFocus: input });
  useEffect(() => { results.current?.querySelector(".mi.on")?.scrollIntoView({ block: "nearest" }); }, [selected, query]);
  const go = (item?: SearchItem) => { if (item) { onClose(); item.run(); } };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
    if (e.key === "ArrowDown") { e.preventDefault(); setSel((s) => searchSelection(s, list.length, 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setSel((s) => searchSelection(s, list.length, -1)); }
    else if (e.key === "Enter") { e.preventDefault(); go(list[selected]); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); e.nativeEvent.stopImmediatePropagation(); onClose(); }
  };
  let last = "";
  return (
    <div ref={box} tabIndex={-1} className="menu search-box" role="dialog" aria-modal="true" aria-label={t("search.title")}>
      <div className="search-head">
        <label className="search-in"><LineIcon name="search" />
          <input ref={input} type="search" enterKeyHint="search" aria-label={t("search.title")} role="combobox" aria-autocomplete="list" aria-expanded={list.length > 0} aria-controls={resultId} aria-activedescendant={selected >= 0 ? optionId(selected) : undefined} value={query} placeholder={t("search.placeholder")} onChange={(e) => { setQuery(e.target.value); setSel(0); }} onKeyDown={onKey} />
          <i className="key" aria-hidden="true">{t("keys.escape")}</i>
        </label>
        <button type="button" className="sk icb search-close" title={t("app.close")} aria-label={t("app.close")} onClick={onClose}><LineIcon name="x" /></button>
      </div>
      <div className="search-list" ref={results}>
        <div id={resultId} role="listbox" aria-label={t("search.title")} hidden={!list.length}>{list.map((item, i) => {
          const head = item.group !== last ? (last = item.group) : null;
          return (
            <div key={item.id} role="presentation">
              {head && <div className="search-group" aria-hidden="true">{head}</div>}
              <button type="button" role="option" id={optionId(i)} tabIndex={-1} aria-selected={i === selected} aria-label={[item.group, item.label, item.hint].filter(Boolean).join(" · ")} className={`mi${i === selected ? " on" : ""}`} onPointerEnter={(e) => { if (e.pointerType === "mouse") setSel(i); }} onFocus={() => setSel(i)} onClick={() => go(item)}>
                {item.face ? <Face {...item.face} /> : <Icon name={item.icon} />}
                <div className="tx"><b>{item.label}</b>{item.hint && <small>{item.hint}</small>}</div>
              </button>
            </div>
          );
        })}</div>
        {!list.length && <p className="note" role="status">{t("search.none", { query })}</p>}
      </div>
    </div>
  );
}
