// The rows of the Settings pages: a setting with its help sentence, a choice, a group title and
// the « more settings » block.
import { useContext, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Sk, ToggleLabel } from "../../components/ui";

/** A setting: its name, one plain sentence (`desc` replaces settings.<k>.desc), then its control
 *  beside them, or under them when `wide` (a row of many buttons, as the folders to open). */
export function Opt({ k, desc, dim, wide, children }: { k: string; desc?: string; dim?: boolean; wide?: boolean; children: ReactNode }) {
  const { t } = useTranslation();
  const name = t(`settings.${k}.name`);
  return (
    <div className={`opt${dim ? " dim" : ""}${wide ? " wide" : ""}`} role="group" aria-label={name}>
      <div className="tx"><b>{name}</b><small>{desc ?? t(`settings.${k}.desc`)}</small></div>
      <ToggleLabel.Provider value={name}>{children}</ToggleLabel.Provider>
    </div>
  );
}

/** The title of a group of settings. */
export function Group({ children }: { children: ReactNode }) {
  return <h2 className="vt opt-group">{children}</h2>;
}

/** A choice among a few labels: two as buttons side by side, three or more as a list. */
export function Seg({ items, value, onChange, disabled }: { items: string[]; value: number; onChange: (i: number) => void; disabled?: boolean }) {
  const name = useContext(ToggleLabel);
  if (items.length < 3) return <div className="seg">{items.map((label, i) => <Sk key={i} size="sm" on={i === value} disabled={disabled} onClick={() => onChange(i)}>{label}</Sk>)}</div>;
  // data-list: the arrows leave it for the next control, A on a controller takes the next choice (lib/nav.ts).
  return (
    <select className="field sm opt-list" data-list aria-label={name} value={value < 0 ? "" : value} disabled={disabled} onChange={(e) => onChange(Number(e.target.value))}>
      {value < 0 && <option value="" disabled hidden />}
      {items.map((label, i) => <option key={i} value={i}>{label}</option>)}
    </select>
  );
}
/** A choice among values of the game's settings, shown with these labels. */
export function Pick({ values, labels, value, onChange, disabled }: { values: string[]; labels: string[]; value: string | undefined; onChange: (v: string) => void; disabled?: boolean }) {
  return <Seg items={labels} value={disabled ? -1 : values.indexOf(value ?? "")} disabled={disabled} onChange={(i) => onChange(values[i])} />;
}
