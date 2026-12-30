// The list of a page's parts, on its left: Settings, the wiki, and the three pages of the Mods tab.
import { Fragment, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { useTranslation } from "react-i18next";
import type { SoloPageId } from "./Nav";
import { Select, Sk } from "./ui";
import { Icon } from "../icons/Icon";
import { isMobileLayout, resetMobileScroll } from "../lib/mobile";
import type { FilledName } from "../icons/Icon";
import type { EditorTab } from "../pages/editor/context";
import { nextSettingsSection } from "../pages/settings/sections";

export interface SidePart { id: string; icon: FilledName; label: string; /** The title over the group it starts. */ head?: string; /** A number beside its name. */ count?: number }

/** Where the list keeps its icons only (settings.css). */
const NARROW = "(max-width: 1240px)";

/** The focus was in a list that goes away: the one that takes its place in the same step has it. */
let held = false;

/** `into`: what the right arrow enters, the panel beside the list. */
export function SideMenu({ label, parts, on, onPick, into }: { label: string; parts: SidePart[]; on: string; onPick: (id: string) => void; into: RefObject<HTMLElement | null> }) {
  const menu = useRef<HTMLDivElement>(null);
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const at = matchMedia(NARROW), read = () => setNarrow(at.matches);
    read();
    at.addEventListener("change", read);
    return () => at.removeEventListener("change", read);
  }, []);
  useLayoutEffect(() => {
    const list = menu.current;
    if (held) list?.querySelector<HTMLElement>(".sk.on")?.focus();
    held = false;
    return () => { held = !!list?.contains(document.activeElement); queueMicrotask(() => { held = false; }); };
  }, []);
  useEffect(() => { if (!isMobileLayout()) menu.current?.querySelector(".sk.on")?.scrollIntoView?.({ block: "nearest" }); }, [on]);
  const groups: { label?: string; parts: SidePart[] }[] = [];
  for (const p of parts) {
    if (!groups.length || p.head) groups.push({ label: p.head, parts: [] });
    groups[groups.length - 1].parts.push(p);
  }
  const current = parts.find((p) => p.id === on);
  const options = (g: SidePart[]) => g.map((p) => <option key={p.id} value={p.id}>{p.label}{p.count ? ` (${p.count})` : ""}</option>);
  const onKeyDown = (e: KeyboardEvent) => {
    let to: HTMLElement | null | undefined;
    if (e.key === "ArrowRight") to = into.current?.querySelector<HTMLElement>("button:not([disabled]), [role='switch'][tabindex='0'], input:not([disabled]), select:not([disabled])");
    else {
      const next = nextSettingsSection(parts.map((p) => p.id), on, e.key);
      if (!next) return;
      onPick(next);
      to = menu.current?.querySelectorAll<HTMLElement>("button")[parts.findIndex((p) => p.id === next)];
    }
    if (!to) return;
    e.preventDefault();
    e.stopPropagation();
    to.focus();
  };
  return (
    <>
    <div className="mobile-section">
      {current && <Icon name={current.icon} />}
      <Select aria-label={label} value={on} onChange={(e) => { onPick(e.target.value); resetMobileScroll(); }}>
        {groups.map((g, i) => g.label ? <optgroup key={i} label={g.label}>{options(g.parts)}</optgroup> : <Fragment key={i}>{options(g.parts)}</Fragment>)}
      </Select>
    </div>
    <div ref={menu} className="side-menu" role="tablist" aria-orientation="vertical" aria-label={label} onKeyDown={onKeyDown}>
      {parts.map((p) => <Fragment key={p.id}>
        {p.head && <span className="vt side-head" role="presentation">{p.head}</span>}
        <Sk role="tab" icon={p.icon} label={p.count ? `${p.label} (${p.count})` : p.label} title={narrow ? p.label : undefined} on={on === p.id} onClick={() => onPick(p.id)}><span>{p.label}</span>{!!p.count && <em className="side-count">{p.count}</em>}</Sk>
      </Fragment>)}
    </div>
    </>
  );
}

/** How the pages of the Mods tab lead to each other. */
export interface ModsWays { randomizer: boolean; onPage: (page: SoloPageId) => void; onEditor: (tab: EditorTab) => void }

export const editorTabs: [EditorTab, FilledName, string][] = [
  ["players", "player", "editor.players"], ["teams", "pitch", "editor.teams"], ["matches", "ball", "editor.matches"],
  ["moves", "technique", "wiki.moves"], ["shops", "shop", "editor.shops"], ["changes", "pen", "editor.changes"],
];

/** The Mods tab: the mods installed, the Randomizer and the editor's pages, in one list. `tabs`: those the version played has. */
export function ModsMenu({ on, ways, tabs = editorTabs, changes, into }: { on: "mods" | "randomizer" | EditorTab; ways: ModsWays; tabs?: typeof editorTabs; changes?: number; into: RefObject<HTMLElement | null> }) {
  const { t } = useTranslation();
  const pages: [SoloPageId, FilledName, string][] = [["mods", "mods", "mods.listed"], ...(ways.randomizer ? [["randomizer", "dice", "tabs.randomizer"] as [SoloPageId, FilledName, string]] : [])];
  return <SideMenu label={t("tabs.mods")} on={on} into={into} parts={[
    ...pages.map(([id, icon, label], i) => ({ id, icon, label: t(label), head: i ? undefined : t("tabs.mods") })),
    ...tabs.map(([id, icon, label], i) => ({ id, icon, label: t(label), head: i ? undefined : t("tabs.editor"), count: id === "changes" ? changes : undefined })),
  ]} onPick={(id) => (id === "mods" || id === "randomizer" ? ways.onPage(id) : ways.onEditor(id as EditorTab))} />;
}
