import { useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Tag } from "./ui";
import { Icon, type FilledName } from "../icons/Icon";
import { wikiOffered, type LauncherMode } from "../data/source";

/** The Solo side's pages. */
export type SoloPageId = "home" | "saves" | "achievements" | "gallery" | "mods" | "randomizer" | "editor" | "wiki" | "settings";
/** The Multiplayer side's pages (IE1 online); Settings is shared, with only what applies online. */
export type MultiPageId = "online" | "character" | "friends" | "club" | "account" | "settings";
export type PageId = SoloPageId | MultiPageId;

/** Every page, in the order Q / E go through them: those of a tab follow each other. */
export const pages: [SoloPageId, FilledName][] = [
  ["home", "home"], ["saves", "save"], ["achievements", "trophy"], ["gallery", "image"], ["mods", "mods"], ["randomizer", "dice"], ["editor", "pen"], ...(wikiOffered ? [["wiki", "map"] as [SoloPageId, FilledName]] : []), ["settings", "gear"],
];
interface Tab { label: string; icon: FilledName; pages: SoloPageId[]; /** Its pages are listed on their left (SideMenu.tsx), not under the bar. */ side?: true }
/** The Solo tabs beside Home (HomeTab): few, so that the bar stays short. A tab of several pages opens the first one and shows the others
 *  under the bar (SubNav). Settings is the gear of the title bar. */
export const tabs: Tab[] = [
  { label: "tabs.myGame", icon: "save", pages: ["saves", "achievements", "gallery"] },
  { label: "tabs.mods", icon: "mods", pages: ["mods", "randomizer", "editor"], side: true },
  ...(wikiOffered ? [{ label: "tabs.wiki", icon: "map", pages: ["wiki"] }] as Tab[] : []),
];
export const multiPages: [MultiPageId, FilledName][] = [
  ["online", "home"], ["character", "jersey"], ["friends", "ball"], ["club", "trophy"], ["account", "lock"], ["settings", "gear"],
];

/** The side's pages; the Randomizer only for the games it knows. */
export function pagesOf(mode: LauncherMode, randomizer = true): [PageId, FilledName][] {
  return mode === "multi" ? multiPages : randomizer ? pages : pages.filter(([id]) => id !== "randomizer");
}

/** The pages beside this one in its tab, under the title bar; none for a page alone in its tab. */
export function siblingsOf(page: PageId, mode: LauncherMode, randomizer = true): [PageId, FilledName][] {
  const tab = mode === "solo" ? tabs.find((g) => (g.pages as PageId[]).includes(page)) : undefined;
  return tab && !tab.side && tab.pages.length > 1 ? pagesOf(mode, randomizer).filter(([id]) => (tab.pages as PageId[]).includes(id)) : [];
}

/** A page's name in the tabs: the Multiplayer side has its own names (multi.tabs). */
export function pageLabel(id: PageId, mode: LauncherMode): string {
  return mode === "multi" && id !== "settings" ? `multi.tabs.${id}` : `tabs.${id}`;
}

type NavProps = { page: PageId; mode: LauncherMode; onPage: (p: PageId) => void };

/** The way home, first of the tabs on both sides, lit there: its house always shows, its name where there is room (lib/fit.ts). */
function HomeTab({ page, mode, onPage }: NavProps) {
  const { t } = useTranslation();
  const home: PageId = mode === "multi" ? "online" : "home";
  return <Sk className="home-tab" icon="home" title={t("tabs.home")} on={page === home} onClick={() => onPage(home)}><span>{t("tabs.home")}</span></Sk>;
}

/** The tabs, in the title bar. */
export function Nav({ page, mode, requests = 0, onPage }: NavProps & {
  /** Friend requests waiting for an answer: their number on the Friends tab. */
  requests?: number;
}) {
  const { t } = useTranslation();
  if (mode === "solo") {
    return (
      <nav className="nav">
        <HomeTab page={page} mode={mode} onPage={onPage} />
        {tabs.map((g) => <Sk key={g.label} icon={g.icon} on={(g.pages as PageId[]).includes(page)} title={t(g.label)} onClick={() => onPage(g.pages[0])}><span>{t(g.label)}</span></Sk>)}
      </nav>
    );
  }
  return (
    <nav className="nav">
      <HomeTab page={page} mode={mode} onPage={onPage} />
      {multiPages.filter(([id]) => id !== "settings" && id !== "online").map(([id, icon]) => <Sk key={id} icon={icon} on={page === id} title={t(pageLabel(id, mode))} onClick={() => onPage(id)}><span>{t(pageLabel(id, mode))}</span>
        {id === "friends" && requests > 0 && <Tag tone="solid" count size="sm" title={t("multi.play.requests", { count: requests })}>{requests}</Tag>}</Sk>)}
    </nav>
  );
}

/** The same sections as the desktop tabs, placed within reach of a thumb instead of
 *  squeezing all desktop controls into the title bar. A landscape phone uses the side rail.
 *  This does not open any page that is hidden from the desktop launcher. */
export function MobileNav({ page, mode, requests = 0, onPage }: NavProps & { requests?: number }) {
  const { t } = useTranslation();
  const dock = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const el = dock.current;
    if (el?.clientWidth && el.clientHeight) el.querySelector<HTMLElement>('[aria-current="page"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [page, mode]);
  const items = mode === "solo"
    ? [...[{ label: "tabs.home", icon: "home" as const, pages: ["home"] as PageId[] }], ...tabs,
      { label: "tabs.settings", icon: "gear" as const, pages: ["settings"] as PageId[] }]
    : multiPages.map(([id, icon]) => ({ label: pageLabel(id, mode), icon, pages: [id] as PageId[] }));
  return (
    <nav ref={dock} className="mobile-dock" aria-label="IE Recomp">
      {items.map(({ label, icon, pages }) => {
        const active = pages.includes(page);
        return <button key={label} type="button" className={`dock-tab${active ? " active" : ""}`} aria-current={active ? "page" : undefined} onClick={() => onPage(pages[0])}>
          <span className="dock-icon"><Icon name={icon} />{pages[0] === "friends" && requests > 0 && <Tag tone="solid" count size="sm" title={t("multi.play.requests", { count: requests })}>{requests}</Tag>}</span>
          <span>{t(label)}</span>
        </button>;
      })}
    </nav>
  );
}

/** The pages of the tab shown, under the title bar. */
export function SubNav({ page, mode, randomizer, onPage }: NavProps & { randomizer: boolean }) {
  const { t } = useTranslation();
  const list = siblingsOf(page, mode, randomizer);
  if (!list.length) return null;
  return (
    <nav className="nav subnav" aria-label={t(tabs.find((g) => (g.pages as PageId[]).includes(page))!.label)}>
      {list.map(([id, icon]) => <Sk key={id} icon={icon} on={page === id} onClick={() => onPage(id)}>{t(pageLabel(id, mode))}</Sk>)}
    </nav>
  );
}

/** The switch between the two sides, in the title bar: two slanted buttons, reachable with Tab and
 *  the arrows, M on the keyboard and View (Select) on a controller. The chosen side is marked by
 *  one slanted pill that slides from one button to the other. */
export function ModeSwitch({ mode, locked = false, onMode }: { mode: LauncherMode; locked?: boolean; onMode: (m: LauncherMode) => void }) {
  const { t, i18n } = useTranslation();
  const refs = useRef<Record<LauncherMode, HTMLButtonElement | null>>({ solo: null, multi: null });
  const [pill, setPill] = useState<{ left: number; width: number } | null>(null);
  useLayoutEffect(() => {
    const place = () => {
      const b = refs.current[mode];
      if (b) setPill({ left: b.offsetLeft, width: b.offsetWidth });
    };
    place();
    // The labels change width with the language and once the fonts are loaded.
    void document.fonts?.ready.then(place);
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [mode, i18n.language]);
  return (
    <div className={`mode-switch is-${mode}`} role="radiogroup" aria-label={t("multi.switch.label")} title={t("multi.switch.hint")}>
      {pill && <i className="mode-pill" aria-hidden="true" style={{ transform: `translateX(${pill.left}px)`, width: pill.width }} />}
      {(["solo", "multi"] as const).map((m) => (
        <button key={m} ref={(el) => { refs.current[m] = el; }} type="button" role="radio" aria-checked={mode === m}
          className={`sk mode-${m}${mode === m ? " on" : ""}`} disabled={locked && mode !== m} onClick={() => onMode(m)}>
          {t(`multi.switch.${m}`)}
        </button>
      ))}
    </div>
  );
}
