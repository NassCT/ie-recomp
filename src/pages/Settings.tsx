// The Settings page: the list of its pages on the left, the one chosen on the right
// (pages/settings/). The display and the controls are also in the game's pause menu: both read and
// write the same [video], [keyboard] and [gamepad] of the game's settings file, with the same names
// and the same one-sentence explanations. What only matters while playing (the sound, the
// fast-forward, the rewind…) is in the pause menu alone.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { AndroidSection } from "../components/AndroidExport";
import { Credits } from "../components/Credits";
import type { Note } from "../components/Dialogs";
import { More, PageTitle, Sk } from "../components/ui";
import { gameName, gameSettings, setGameSettings, type GameSettings } from "../data/source";
import type { Game } from "../data/types";
import { inTauri } from "../lib/backend";
import { is3ds } from "../lib/cartridges";
import { errorText } from "../lib/errors";
import { takeGameChoice } from "../lib/pad";
import { getUpdateStatus } from "../lib/updates";
import { AccessibilitySection } from "./settings/Accessibility";
import { AdvancedSection } from "./settings/Advanced";
import { ControlsSection } from "./settings/Controls";
import { DisplaySection } from "./settings/Display";
import { LauncherSection } from "./settings/Launcher";
import { OnlinePrefsSection } from "./settings/Online";
import { PlaySection, hasPlayFeatures } from "./settings/Play";
import { SavesSection } from "./settings/Saves";
import { DevKitBadge, Updates } from "./settings/Updates";
import { entryOf, gameParts, multiOnlySettings, nextSettingsSection, sectionOf, sections, soloOnlySettings } from "./settings/sections";

export function Settings({ game, open, multi = false, onNote, onNews, onRebuild, onLogs }: {
  /** The Multiplayer side: only what applies online (no solo saves, folders, cheat shortcuts). */
  multi?: boolean;
  /** The version played: the game's settings shown and changed are its own (its settings file,
   *  one per region's engine game); read again when another one is played. */
  game?: Game; open?: string; onNote: (n: Note) => void; onNews: () => void;
  /** Prepares the game again (the home page shows the preparation). */
  onRebuild: () => Promise<void>;
  /** Opens the game's logs (App.tsx). */
  onLogs: () => void }) {
  const { t } = useTranslation();
  // The section may come from the address (#settings/controls), handy for screenshots.
  const [asked] = useState(() => open ?? location.hash.split("/")[1]);
  const [section, setSection] = useState(() => {
    return asked || !multi ? sectionOf(asked) : "online";
  });
  const [g, setG] = useState<GameSettings | null>(null);
  const [ver, setVer] = useState<{ launcher?: string | null; kit?: string | null; kit3ds?: string | null; dev?: boolean }>({});
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  useEffect(() => {
    let alive = true;
    gameSettings().then((s) => { if (!alive) return; setG(s); takeGameChoice(s["ui.button_icons"]); }).catch(fail);
    getUpdateStatus({ localOnly: true }).then((s) => { if (alive) setVer({ launcher: s.launcher.current, kit: s.kit.current, kit3ds: s.kit3ds?.current, dev: s.kit.dev }); }).catch(() => {});
    // The pause menu may have changed the display, the sound or the controls: read again when the
    // game closes, so the page open behind it shows what the game wrote.
    let off: (() => void) | undefined;
    if (inTauri) {
      void listen("game-exited", () => { gameSettings().then((s) => { if (alive) setG(s); }).catch(() => {}); })
        .then((f) => { if (alive) off = f; else f(); }).catch(() => {});
    }
    return () => { alive = false; off?.(); };
  }, [fail, game?.id]);
  const save = (changes: GameSettings) => {
    setG((old) => old && { ...old, ...changes });
    setGameSettings(changes).then(setG).catch((e) => { fail(e); gameSettings().then(setG).catch(() => {}); });
  };
  const ctr = is3ds(game);
  const shown = (id: string) => (multi ? !soloOnlySettings.includes(id) : !multiOnlySettings.includes(id));
  const visibleSections = sections.filter(([id]) => shown(id));
  const parts = gameParts.filter(([id]) => shown(id) && (id !== "play" || (!!game && hasPlayFeatures(g, game))));
  const activeSection = (entryOf(section) === "game" ? parts : visibleSections).some(([id]) => id === section) ? section : "display";
  const entry = entryOf(activeSection);
  const optsRef = useRef<HTMLDivElement>(null);
  const sideMenuRef = useRef<HTMLDivElement>(null);
  const sectionIds = visibleSections.map(([id]) => id);

  // Reset options scroll and keep the active sidebar item visible whenever switching section.
  useEffect(() => {
    if (optsRef.current) optsRef.current.scrollTop = 0;
    const activeBtn = sideMenuRef.current?.querySelector<HTMLElement>(".sk.on");
    if (activeBtn && typeof activeBtn.scrollIntoView === "function") activeBtn.scrollIntoView({ block: "nearest" });
  }, [activeSection]);

  // Jumping straight to a section from Search (Ctrl+K) moves focus cleanly into its options panel.
  useEffect(() => {
    if (!open) return;
    optsRef.current?.focus({ preventScroll: true });
  }, [open]);

  // What is asked for in Advanced is at the bottom of the page, whose settings are still being read: followed as they come.
  useEffect(() => {
    const opts = optsRef.current;
    if (asked !== "advanced" || !opts) return;
    const show = () => opts.querySelector(".more")?.scrollIntoView({ block: "start" });
    show();
    const seen = new MutationObserver(show);
    seen.observe(opts, { childList: true, subtree: true });
    const stop = window.setTimeout(() => seen.disconnect(), 1000);
    return () => { window.clearTimeout(stop); seen.disconnect(); };
  }, [asked]);

  const onSideKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "ArrowRight") {
      const firstControl = optsRef.current?.querySelector<HTMLElement>("button:not([disabled]), [role='switch'][tabindex='0'], input:not([disabled]), select:not([disabled])");
      if (firstControl) {
        e.preventDefault();
        e.stopPropagation();
        firstControl.focus();
      }
      return;
    }
    const next = nextSettingsSection(sectionIds, entry, e.key);
    if (!next) return;
    e.preventDefault();
    e.stopPropagation();
    setSection(sectionOf(next));
    const idx = sectionIds.indexOf(next);
    const btn = sideMenuRef.current?.querySelectorAll<HTMLButtonElement>("button")[idx];
    btn?.focus();
    btn?.scrollIntoView({ block: "nearest" });
  };

  const onSettingsKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (!optsRef.current) return;
    const target = e.target;
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return;
    if (e.key === "PageDown") {
      e.preventDefault();
      optsRef.current.scrollBy({ top: Math.max(180, optsRef.current.clientHeight * 0.75), behavior: "smooth" });
    } else if (e.key === "PageUp") {
      e.preventDefault();
      optsRef.current.scrollBy({ top: -Math.max(180, optsRef.current.clientHeight * 0.75), behavior: "smooth" });
    }
  };

  const family = game ? t(`games.family.${game.game}`, { defaultValue: gameName(t, game) }) : "";
  const bodies: Record<string, () => ReactNode> = {
    online: () => <OnlinePrefsSection onNote={onNote} />,
    display: () => g && <DisplaySection g={g} save={save} ctr={ctr} family={family} />,
    controls: () => <ControlsSection key={g ? "read" : "reading"} g={g} save={save} ctr={ctr} multi={multi} />,
    play: () => g && <PlaySection g={g} save={save} game={game} />,
    launcher: () => <>
      <LauncherSection multi={multi} g={g} save={save} ctr={ctr} gameId={game?.id} onNote={onNote} onNews={onNews} />
      {!multi && <SavesSection onNote={onNote} />}
      <More label={t("settings.sections.advanced")} open={asked === "advanced"}>
        <AdvancedSection onNote={onNote} onRebuild={onRebuild} onLogs={onLogs} hasGame={!!game} multi={multi} />
      </More>
    </>,
    accessibility: () => <AccessibilitySection onNote={onNote} g={g} save={save} multi={multi} />,
    android: () => <AndroidSection onNote={onNote} />,
    about: () => <><Updates onNote={onNote} onNews={onNews} /><Credits version={ver.launcher} kit={ver.kit} kit3ds={ver.kit3ds} badge={ver.dev && <DevKitBadge version={ver.kit} />} /></>,
  };

  return (
    <>
      <PageTitle title={t("settings.title")} className="settings-ttl">{game ? t("settings.forGame", { game: family }) : t("settings.subtitle")}</PageTitle>
      <div className="page settings" onKeyDown={onSettingsKeyDown}>
        <div ref={sideMenuRef} className="side-menu" role="tablist" aria-orientation="vertical" aria-label={t("settings.title")} onKeyDown={onSideKeyDown}>
          {visibleSections.map(([id, icon]) => <Sk key={id} role="tab" icon={icon} on={entry === id} onClick={() => setSection(sectionOf(id))}>{t(`settings.sections.${id}`)}</Sk>)}
        </div>
        <div ref={optsRef} className="vp opts" role="region" aria-label={t(`settings.sections.${activeSection}`)} tabIndex={-1}>
          {entry === "game" && parts.length > 1 && <div className="seg opts-parts" role="tablist" aria-label={t("settings.sections.game")}>
            {parts.map(([id, icon]) => <Sk key={id} role="tab" size="sm" icon={icon} on={activeSection === id} onClick={() => setSection(id)}>{t(`settings.sections.${id}`)}</Sk>)}
          </div>}
          {bodies[activeSection]()}
        </div>
      </div>
    </>
  );
}
