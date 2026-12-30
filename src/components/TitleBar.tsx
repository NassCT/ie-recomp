import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { win } from "../lib/backend";
import { useBarFit } from "./useBarFit";
import { isMobileLayout } from "../lib/mobile";
import type { Game } from "../data/types";
import { AccountBadge } from "./account/AccountWindow";
import { GameButton } from "./GameButton";
import { ModeSwitch, Nav, pageLabel, type PageId } from "./Nav";
import type { LauncherMode } from "../data/source";

type Props = {
  game: Game; noGame: boolean; inventoryUnknown?: boolean; page: PageId; onPage: (p: PageId) => void;
  /** Friend requests waiting for an answer (the Friends tab). */
  requests?: number;
  menu: string | null; music: boolean;
  onGame: () => void; onMusic: () => void; onLanguage: () => void; onSearch: () => void; onSupport: () => void;
  /** The side shown, and the switch between Solo and Multiplayer (absent: no online server). */
  mode?: LauncherMode; modeLocked?: boolean; onMode?: (m: LauncherMode) => void;
};

/** The bar moves the window from anywhere that is not a button (logo and text included);
 *  a double click maximizes it. */
function dragWindow(e: React.MouseEvent) {
  if (isMobileLayout() || e.button !== 0 || (e.target as HTMLElement).closest("button, input, a")) return;
  if (e.detail === 2) win.toggleMaximize();
  else win.startDragging();
}

/** Top bar: name, game, tabs, search, music, language, account, settings, window. */
export function TitleBar({ game, noGame, inventoryUnknown, page, onPage, requests, menu, music, onGame, onMusic, onLanguage, onSearch, onSupport, mode = "solo", modeLocked = false, onMode }: Props) {
  const { t, i18n } = useTranslation();
  // The launcher's name leads home too, as on a web site.
  const home: PageId = mode === "multi" ? "online" : "home";
  const bar = useRef<HTMLElement>(null);
  useBarFit(bar, [i18n.language, mode, !!onMode, game.id, noGame, inventoryUnknown, page, requests].join());
  return (
    <header ref={bar} className={`tbar${onMode ? " has-modes" : ""}`} onMouseDown={dragWindow}>
      <button className="brand" tabIndex={-1} title={t(pageLabel(home, mode))} aria-label={`IE Recomp : ${t(pageLabel(home, mode))}`}
        onClick={() => onPage(home)}>IE <span>RECOMP</span></button>
      {onMode && <ModeSwitch mode={mode} locked={modeLocked} onMode={onMode} />}
      <GameButton game={game} noGame={noGame} inventoryUnknown={inventoryUnknown} locked={modeLocked} open={menu === "game"} onClick={onGame} />
      <Nav page={page} mode={mode} requests={requests} onPage={onPage} />
      <div className="tbar-end">
        <button className="sk search" title={t("app.search")} onClick={onSearch}><LineIcon name="search" /> <span>{t("app.search")}</span><i className="key">{t("keys.ctrlK")}</i></button>
        <button className={`sk icb${music ? "" : " muted"}${menu === "music" ? " on" : ""}`} title={t("app.music")} aria-expanded={menu === "music"} onClick={onMusic}><Icon name="music" /></button>
        <button className={`sk langsel${menu === "lang" ? " on" : ""}`} title={t("app.language")} aria-expanded={menu === "lang"} onClick={onLanguage}>
          <Icon name="language" /><span>{i18n.language.slice(0, 2).toUpperCase()}</span><LineIcon name="down" /></button>
        {mode === "solo" && <AccountBadge game={game} />}
        <button className={`sk icb desktop-settings${page === "settings" ? " on" : ""}`} title={t("tabs.settings")} aria-pressed={page === "settings"} onClick={() => onPage("settings")}><Icon name="gear" /></button>
        <button className={`sk icb support-button${menu === "support" ? " on" : ""}`} aria-label={t("saves.more")} title={t("saves.more")} aria-expanded={menu === "support"} onClick={onSupport}><Icon name="info" /></button>
      </div>
      <div className="wc">
        <button title={t("app.minimize")} onClick={win.minimize}><LineIcon name="min" /></button>
        <button title={t("app.maximize")} onClick={win.toggleMaximize}><LineIcon name="max" /></button>
        <button className="close" title={t("app.close")} onClick={win.close}><LineIcon name="x" /></button>
      </div>
    </header>
  );
}
