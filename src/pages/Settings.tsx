// The Settings page: the list of its pages on the left, the one chosen on the right
// (pages/settings/). The game's pages are those of its pause menu, in the same order: both read and
// write the same settings file, with the same names and the same one-sentence explanations.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { AndroidSection } from "../components/AndroidExport";
import { Credits } from "../components/Credits";
import type { MobileCartridgeLink } from "../components/MobileCartridge";
import type { Note } from "../components/Dialogs";
import { SideMenu } from "../components/SideMenu";
import { PageTitle } from "../components/ui";
import { gameName, gameSettings, setGameSettings, type GameSettings } from "../data/source";
import type { Game } from "../data/types";
import { inTauri } from "../lib/backend";
import { is3ds } from "../lib/cartridges";
import { errorText } from "../lib/errors";
import { takeGameChoice } from "../lib/pad";
import { AccessibilitySection } from "./settings/Accessibility";
import { AdvancedSection } from "./settings/Advanced";
import { ControlsSection } from "./settings/Controls";
import { DisplaySection } from "./settings/Display";
import { LauncherSection } from "./settings/Launcher";
import { OnlinePrefsSection } from "./settings/Online";
import { PlaySection } from "./settings/Play";
import { SavesSection } from "./settings/Saves";
import { SoundSection } from "./settings/Sound";
import { Updates } from "./settings/Updates";
import { headOf, multiOnlySettings, sectionOf, sections, soloOnlySettings } from "./settings/sections";

export function Settings({ game, open, multi = false, onNote, onNews, onRebuild, onLogs, cartridgeLink }: {
  /** The Multiplayer side: only what applies online (no solo saves, folders, cheat shortcuts). */
  multi?: boolean;
  /** The version played: the game's settings shown and changed are its own (its settings file,
   *  one per region's engine game); read again when another one is played. */
  game?: Game; open?: string; onNote: (n: Note) => void; onNews: () => void;
  /** Prepares the game again (the home page shows the preparation). */
  onRebuild: () => Promise<void>;
  /** Opens the game's logs (App.tsx). */
  onLogs: () => void; cartridgeLink?: MobileCartridgeLink }) {
  const { t } = useTranslation();
  // The section may come from the address (#settings/controls), handy for screenshots.
  const [asked] = useState(() => open ?? location.hash.split("/")[1]);
  const [section, setSection] = useState(() => {
    return asked || !multi ? sectionOf(asked) : "online";
  });
  const [g, setG] = useState<GameSettings | null>(null);
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  const settingsScope = useRef(0);
  const settingsWrite = useRef(0);
  useEffect(() => {
    const scope = ++settingsScope.current;
    const refresh = (report: boolean) => {
      const write = settingsWrite.current;
      gameSettings(game?.id ?? null).then((s) => {
        if (settingsScope.current !== scope || settingsWrite.current !== write) return;
        setG(s); takeGameChoice(s["ui.button_icons"]);
      }).catch(e => { if (report && settingsScope.current === scope && settingsWrite.current === write) fail(e); });
    };
    setG(null);
    refresh(true);
    // The pause menu may have changed the display, the sound or controls.
    let off: (() => void) | undefined;
    if (inTauri) {
      void listen("game-exited", () => refresh(false))
        .then((f) => { if (settingsScope.current === scope) off = f; else f(); }).catch(() => {});
    }
    return () => { settingsScope.current++; off?.(); };
  }, [fail, game?.id]);
  const save = (changes: GameSettings) => {
    const scope = settingsScope.current, write = ++settingsWrite.current;
    const code = game?.id ?? null;
    const latest = () => settingsScope.current === scope && settingsWrite.current === write;
    setG((old) => old && { ...old, ...changes });
    setGameSettings(changes, code).then(s => { if (latest()) setG(s); }).catch((e) => {
      fail(e);
      if (latest()) gameSettings(code).then(s => { if (latest()) setG(s); }).catch(() => {});
    });
  };
  const ctr = is3ds(game);
  const shown = (id: string) => (multi ? !soloOnlySettings.includes(id) : !multiOnlySettings.includes(id));
  const visibleSections = sections.filter(([id]) => shown(id) && (id !== "play" || !!game));
  const activeSection = visibleSections.some(([id]) => id === section) ? section : "display";
  const optsRef = useRef<HTMLDivElement>(null);

  // Reset options scroll whenever switching section.
  useEffect(() => {
    if (optsRef.current) optsRef.current.scrollTop = 0;
  }, [activeSection]);

  // Jumping straight to a section from Search (Ctrl+K) moves focus cleanly into its options panel.
  useEffect(() => {
    if (!open) return;
    optsRef.current?.focus({ preventScroll: true });
  }, [open]);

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
    play: () => g && game && <PlaySection g={g} save={save} game={game} ctr={ctr} onNote={onNote} />,
    display: () => g && <DisplaySection g={g} save={save} ctr={ctr} family={family} ownMenus={game?.game === "iego" || game?.id === "YEEJ"} />,
    sound: () => g && <SoundSection g={g} save={save} ctr={ctr} />,
    controls: () => <ControlsSection key={g ? "read" : "reading"} g={g} save={save} ctr={ctr} multi={multi} hasGame={!!game} />,
    accessibility: () => <AccessibilitySection onNote={onNote} g={g} save={save} multi={multi} />,
    launcher: () => <LauncherSection multi={multi} g={g} save={save} ctr={ctr} gameId={game?.id} onNote={onNote} onNews={onNews} />,
    saves: () => <SavesSection key={`${game?.id ?? "unselected"}:${game?.ready ? "ready" : "pending"}`} gameCode={game?.id ?? null} gameReady={!!game?.ready} onNote={onNote} />,
    advanced: () => <AdvancedSection onNote={onNote} onRebuild={onRebuild} onLogs={onLogs} hasGame={!!game} multi={multi} cartridgeLink={cartridgeLink} ctr={ctr} />,
    android: () => <AndroidSection onNote={onNote} />,
    about: () => <><Updates onNote={onNote} onNews={onNews} /><Credits /></>,
  };

  return (
    <>
      <PageTitle title={t("settings.title")} className="settings-ttl">{game ? t("settings.forGame", { game: family }) : t("settings.subtitle")}</PageTitle>
      <div className="page settings" onKeyDown={onSettingsKeyDown}>
        <SideMenu label={t("settings.title")} on={activeSection} onPick={setSection} into={optsRef} parts={visibleSections.map(([id, icon], i) => ({
          id, icon, label: t(`settings.sections.${id}`), head: !i || headOf(visibleSections[i - 1][0]) !== headOf(id) ? t(`settings.heads.${headOf(id)}`) : undefined }))} />
        <div ref={optsRef} className="vp opts" role="region" aria-label={t(`settings.sections.${activeSection}`)} tabIndex={-1}>
          {bodies[activeSection]()}
        </div>
      </div>
    </>
  );
}
