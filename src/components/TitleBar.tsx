import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { win } from "../lib/backend";
import { openLink } from "../data/source";
import type { Game } from "../data/types";
import { AccountBadge } from "./account/AccountWindow";
import { ModeSwitch, Nav, type PageId } from "./Nav";
import type { LauncherMode } from "../data/source";

type Props = {
  game: Game; page: PageId; onPage: (p: PageId) => void;
  /** Friend requests waiting for an answer (the Friends tab). */
  requests?: number;
  menu: string | null; hasUpdate: boolean; music: boolean;
  onUpdate: () => void; onMusic: () => void; onLanguage: () => void; onSearch: () => void;
  /** The side shown, and the switch between Solo and Multiplayer (absent: no online server). */
  mode?: LauncherMode; onMode?: (m: LauncherMode) => void;
};

/** The bar moves the window from anywhere that is not a button (logo and text included);
 *  a double click maximizes it. */
function dragWindow(e: React.MouseEvent) {
  if (e.button !== 0 || (e.target as HTMLElement).closest("button, input, a")) return;
  if (e.detail === 2) win.toggleMaximize();
  else win.startDragging();
}

/** Top bar: name, tabs, search, website, Discord, music, language, update, account, settings, window. */
export function TitleBar({ game, page, onPage, requests, menu, hasUpdate, music, onUpdate, onMusic, onLanguage, onSearch, mode = "solo", onMode }: Props) {
  const { t, i18n } = useTranslation();
  return (
    <header className={`tbar${onMode ? " has-modes" : ""}`} onMouseDown={dragWindow}>
      <div className="brand">IE <span>RECOMP</span></div>
      {onMode && <ModeSwitch mode={mode} onMode={onMode} />}
      <Nav page={page} mode={mode} requests={requests} onPage={onPage} />
      <div className="tbar-end">
        <button className="sk search" title={t("app.search")} onClick={onSearch}><LineIcon name="search" /> <span>{t("app.search")}</span><i className="key">{t("keys.ctrlK")}</i></button>
        <button className="sk icb site" title={t("app.site")} onClick={() => { openLink("site", i18n.language).catch(() => {}); }}><Icon name="site" /></button>
        <button className="sk icb discord" title={t("app.discord")} onClick={() => { openLink("discord").catch(() => {}); }}><Icon name="discord" /></button>
        <button className={`sk icb${music ? "" : " muted"}${menu === "music" ? " on" : ""}`} title={t("app.music")} aria-expanded={menu === "music"} onClick={onMusic}><Icon name="music" /></button>
        <button className={`sk icb${menu === "lang" ? " on" : ""}`} title={t("app.language")} aria-expanded={menu === "lang"} onClick={onLanguage}><Icon name="language" /></button>
        <button className={`sk icb${hasUpdate ? " has-update" : ""}`} title={t("app.update")} onClick={onUpdate}><Icon name="refresh" /></button>
        {mode === "solo" && <AccountBadge game={game} />}
        <button className={`sk icb${page === "settings" ? " on" : ""}`} title={t("tabs.settings")} aria-pressed={page === "settings"} onClick={() => onPage("settings")}><Icon name="gear" /></button>
      </div>
      <div className="wc">
        <button title={t("app.minimize")} onClick={win.minimize}><LineIcon name="min" /></button>
        <button title={t("app.maximize")} onClick={win.toggleMaximize}><LineIcon name="max" /></button>
        <button className="close" title={t("app.close")} onClick={win.close}><LineIcon name="x" /></button>
      </div>
    </header>
  );
}
