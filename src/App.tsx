import { lazy, useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { music as musicPlayer, useMusicPause, useMusicState } from "./lib/music";
import { MusicMenu } from "./components/MusicMenu";
import { useTranslation } from "react-i18next";
import { TitleBar } from "./components/TitleBar";
import type { ModsWays } from "./components/SideMenu";
import { MobileNav, SubNav, multiPages, pageLabel, pages, pagesOf, siblingsOf, type MultiPageId, type PageId } from "./components/Nav";
import { MobileLibrary, MobilePreparationState } from "./components/MobileLibrary";
import { canReprepare, reprepareSelectionMatches } from "./lib/preparationOrigin";
import { MobileTransfer } from "./components/MobileTransfer";
import { MobileCartridgeBusy, type MobileCartridgeLink } from "./components/MobileCartridge";
import { useMobileTransfer } from "./app/useMobileTransfer";
import { useGameLaunch } from "./app/useGameLaunch";
import { launchBusy } from "./lib/gameLaunch";
import { galleryReadGate } from "./lib/galleryScope";
import { resetMobileScroll, isAndroidLauncher } from "./lib/mobile";
import { Sk } from "./components/ui";
import { Footer, type Hint } from "./components/Footer";
import { LangMenu, SaveMenu } from "./components/Menus";
import { GameMenu } from "./components/GameMenu";
import { SwitchEffect } from "./components/SwitchEffect";
import { News } from "./components/News";
import { Home, HomeNew } from "./pages/Home";
import { isIe3, randomizerFor, tableToolState } from "./lib/randomizer";
import type { EditorTarget } from "./pages/editor/context";
import { kit3dsPublished, useUpdates } from "./lib/updates";
import { followAccessibility, motionReduced } from "./lib/accessibility";
import { followTheme } from "./lib/theme";
import { blockingDialogOpen, modalOpen, navigationPaused, pageSide, useNavigation } from "./lib/nav";
import { gameSettings, setGameSettings, discordText, loadGames, setGame, pickCartridge, currentGame, musicSource, importInstall, readiness, kit3dsStatus, type Kit3dsStatus, gameName, type Readiness, launcherSettings, setLauncherSettings, settingsDamaged, mockFailedStart, failedStartBefore, pageUp, pageSettled, kitGoBack, crashReport, damagedCopy, damagedCopyTold, type FailedStart, rebuildGame, loadShots, play as startGame, wikiOffered, multiplayerOffered, linkMobileCartridge } from "./data/source";
import { BugReport, Confirm, Logs, Toast, type Note, type ReportDraft } from "./components/Dialogs";
import { Preparation } from "./components/Preparation";
import { AddCartridge } from "./components/Cartridges";
import { cartridgeTitle, editionOf, is3ds, isComingSoon, rememberRegion, versionPicker, type AddFor, type Edition, type InventoryState } from "./lib/cartridges";
import { PadDialogs } from "./components/PadDialogs";
import { Search } from "./components/Search";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./lib/backend";
import { CLOUD_CHANGED, accountStatus, onlineCloseApproved, onlineGameOf, type AccountStatus } from "./lib/cloud";
import { achievementsFor } from "./data/achievements";
import type { Game, Save, Shot } from "./data/types";
import { Backdrop, reloadArt } from "./lib/art";
import { cartridgeLanguages, isOtherVersion } from "./lib/format";
import { errorCode, errorText } from "./lib/errors";
import { usePreparation, type Prep } from "./lib/preparation";
import i18nInstance, { gameLanguageOf, languages, setLanguage } from "./i18n";
import { DontAsk } from "./app/DontAsk";
import { NoSave } from "./app/NoSave";
import { useMods } from "./app/useMods";
import { useSaves, versionOf } from "./app/useSaves";
import { useSearchItems } from "./app/useSearchItems";
import { useWikiItems } from "./app/useWikiItems";
import type { WikiTarget } from "./pages/wiki/context";
import { takeGameChoice } from "./lib/pad";
import type { LauncherMode, LogFile } from "./data/source";
import { mockReportDraft } from "./data/mock";
import { LazyPage } from "./app/LazyPage";

// App starts on Home in Solo. React.lazy invokes these imports only when the
// existing route conditions actually render the page (no idle preloading).
const Saves = lazy(() => import("./pages/Saves").then((m) => ({ default: m.Saves })));
const NoSave3ds = lazy(() => import("./pages/Saves").then((m) => ({ default: m.NoSave3ds })));
const Mods = lazy(() => import("./pages/Mods").then((m) => ({ default: m.Mods })));
const Achievements = lazy(() => import("./pages/Achievements").then((m) => ({ default: m.Achievements })));
const Gallery = lazy(() => import("./pages/Gallery").then((m) => ({ default: m.Gallery })));
const Settings = lazy(() => import("./pages/Settings").then((m) => ({ default: m.Settings })));
const Multiplayer = lazy(() => import("./pages/Multiplayer").then((m) => ({ default: m.Multiplayer })));
const Editor = lazy(() => import("./pages/Editor").then((m) => ({ default: m.Editor })));
const Wiki = lazy(() => import("./pages/Wiki").then((m) => ({ default: m.Wiki })));


/** In the browser, "?logs" opens the logs window, "?bug" the bug report ("?bug=filled": filled
 *  in, with a screenshot), for screenshots. */
const toolParams = typeof location !== "undefined" ? new URLSearchParams(location.search) : new URLSearchParams();
const startTool = inTauri ? null : toolParams.has("logs") ? "logs" : toolParams.has("bug") ? "report" : null;

type Menu = "save" | "lang" | "game" | "music" | "support" | null;

/** Before the versions are read (Rust `versions`): IE2 Tempête de Feu. */
const defaultGame: Game = { id: "BEEF", nameKey: "games.fire", region: "FR", art: "a18", ready: true, current: true };

const multiHints: [Hint, string][] = [["UD", "hints.select"], ["A", "hints.edit"], ["B", "hints.back"], ["LR", "hints.tabs"]];
const hints: Record<PageId, [Hint, string][]> = {
  online: [["A", "hints.play"], ["B", "hints.back"], ["LR", "hints.tabs"], ["K", "hints.search"]],
  character: multiHints, friends: multiHints, club: multiHints, account: multiHints,
  home: [["A", "hints.play"], ["B", "hints.back"], ["LR", "hints.tabs"], ["K", "hints.search"]],
  saves: [["A", "hints.play"], ["UD", "hints.select"], ["X", "hints.duplicate"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  mods: [["A", "hints.toggle"], ["UD", "hints.select"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  randomizer: [["B", "hints.back"], ["LR", "hints.tabs"]],
  achievements: [["UD", "hints.browse"], ["X", "hints.filter"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  gallery: [["A", "hints.enlarge"], ["X", "hints.copy"], ["Y", "hints.delete"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  wiki: [["A", "hints.select"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  editor: [["B", "hints.back"], ["LR", "hints.tabs"]],
  settings: [["UD", "hints.select"], ["A", "hints.edit"], ["B", "hints.back"], ["LR", "hints.tabs"]],
};
/** A 3DS edition has one game save: nothing to pick or duplicate on its Saves page. */
const hints3dsSaves: [Hint, string][] = [["A", "hints.play"], ["B", "hints.back"], ["LR", "hints.tabs"]];
/** A list page with nothing in it: only the keys that still do something. */
const hintsEmpty: [Hint, string][] = [["B", "hints.back"], ["LR", "hints.tabs"]];
/** Home while the game is being prepared: there is nothing to play yet. */
const hintsPrep: [Hint, string][] = [["LR", "hints.tabs"], ["K", "hints.search"]];

/** Reads the initial state from the address (#page/menu), handy for screenshots and development. */
function fromHash(): { page: PageId; menu: Menu; news: boolean } {
  const [p, m] = location.hash.slice(1).split("/");
  const allowed = multiplayerOffered && !isAndroidLauncher() ? [...pages, ...multiPages] : pages;
  const page = (allowed.some(([id]) => id === p) ? p : "home") as PageId;
  return { page, menu: (["save", "lang", "game"].includes(m) ? m : null) as Menu, news: m === "news" };
}

/** The pause menu of the version played speaks the launcher's language (Settings › Language),
 *  even when that version's settings file was made before, or by the game itself. */
function syncGameLanguage() {
  const lang = gameLanguageOf(i18nInstance.language);
  gameSettings().then((g) => { if (g["ui.language"] !== lang) return setGameSettings({ "ui.language": lang }); }).catch(() => {});
}

export default function App() {
  const { t, i18n } = useTranslation();
  const init = useMemo(fromHash, []);
  const [page, setPage] = useState<PageId>(init.page);
  useEffect(followAccessibility, []);
  useEffect(followTheme, []);
  // The side shown (Solo or Multiplayer), the last one used (launcher settings). The switch is
  // there only when the launcher has an online server (the account is configured).
  const [mode, setModeState] = useState<LauncherMode>("solo");
  const modeRef = useRef<LauncherMode>("solo");
  modeRef.current = mode;
  const [account, setAccount] = useState<AccountStatus | null>(null);
  const accountRefreshTurn = useRef(0);
  const refreshAccount = useCallback(() => {
    const turn = ++accountRefreshTurn.current;
    accountStatus().then((st) => { if (turn === accountRefreshTurn.current) setAccount(st); }).catch(() => {
      if (turn === accountRefreshTurn.current) setAccount({ configured: false, signedIn: false, profile: null, policy: null, offline: true });
    });
  }, []);
  useEffect(() => {
    refreshAccount();
    window.addEventListener(CLOUD_CHANGED, refreshAccount);
    return () => window.removeEventListener(CLOUD_CHANGED, refreshAccount);
  }, [refreshAccount]);
  // Account/cloud access does not reveal the unfinished online game on any platform.
  const online = multiplayerOffered && !!account?.configured && !isAndroidLauncher();
  useEffect(() => {
    launcherSettings().then((c) => {
      if (c.mode !== "multi" || isAndroidLauncher() || !multiplayerOffered) return;
      setModeState("multi");
      setPage((p) => (multiPages.some(([id]) => id === p) ? p : "online"));
    }).catch(() => {});
  }, []);
  // No online server: the Solo side only.
  useEffect(() => { if ((!multiplayerOffered || (account && !account.configured)) && mode === "multi") { setModeState("solo"); setPage("home"); } }, [account, mode]);
  // Switching sides plays a short transition (styles: account.css, « Solo / Multiplayer »).
  const [modeAnim, setModeAnim] = useState<LauncherMode | null>(null);
  const modeAnimTimer = useRef<number | null>(null);
  const onlineLocked = useRef(false);
  const setMode = useCallback((m: LauncherMode) => {
    if (m === modeRef.current || onlineLocked.current || (m === "multi" && (isAndroidLauncher() || !multiplayerOffered))) return;
    setModeState(m);
    setModeAnim(m);
    if (modeAnimTimer.current !== null) window.clearTimeout(modeAnimTimer.current);
    modeAnimTimer.current = window.setTimeout(() => setModeAnim(null), 650);
    setMenu(null);
    // Settings is on both sides; any other page goes to the side's home.
    setPage((p) => (p === "settings" ? p : m === "multi" ? "online" : "home"));
    launcherSettings().then((c) => setLauncherSettings({ ...c, mode: m })).catch(() => {});
  }, []);
  const [menu, setMenu] = useState<Menu>(init.menu);
  const [news, setNews] = useState(init.news);
  // The versions of the game (Tempête de Feu, Tempête de Glace) and the one played (cartridge.rs).
  const [games, setGames] = useState<Game[]>([]);
  /** Solo's cartridge, while the Multiplayer side launches another one (it only plays some). */
  const soloGame = useRef<string | null>(null);
  const [hub, setHubState] = useState({ requests: 0, ready: false, busy: false });
  const setHub = useCallback((state: typeof hub) => { onlineLocked.current = state.busy; setHubState(state); }, []);
  // Choosing a version shows it once the Rust side took it; a slow read of the versions started before a later
  // choice is dropped, so it can never put back the version chosen before (cartridges.ts).
  const [inventory, setInventory] = useState<InventoryState>({ phase: "checking" });
  const [picker] = useState(() => versionPicker({ load: loadGames, set: setGame, show: setGames, onState: setInventory }));
  const android = isAndroidLauncher();
  const musicInventoryKey = useRef<string | null>(null);
  const musicAssociation = useRef(0);
  const reloadGames = useCallback(() => picker.reload().then((verified) => {
    if (android && verified) {
      // Only a verified list of linked sources can start the mobile player.
      // A relink also invalidates the previously loaded source, even if its
      // edition stayed the same. Don't repeat scans on routine refreshes.
      const key = [musicAssociation.current, ...["ie1", "ie2", "ie3"].map((family) => musicSource(family)?.id ?? "")].join("/");
      if (key !== musicInventoryKey.current) {
        musicInventoryKey.current = key;
        void musicPlayer.load(key);
      }
    }
    return verified;
  }).catch(() => false), [picker, android]);
  const inventoryUnknown = android && inventory.phase !== "ready";
  const inventoryUnverified = () => android && !picker.verified();
  useEffect(() => { void reloadGames(); }, [reloadGames]);
  const music = useMusicState().playing;
  const langs = useMemo(languages, []);
  const [search, setSearch] = useState(false);
  useEffect(() => { if (inventoryUnknown) setMenu((m) => m === "game" ? null : m); }, [inventoryUnknown]);
  // A settings page asked from outside (search): Settings opens on it.
  // The wiki's record the search leads to.
  const [wikiAt, setWikiAt] = useState<{ game: string; to: WikiTarget } | null>(null);
  const [editorAt, setEditorAt] = useState<{ game: string; to: EditorTarget } | null>(null);
  const [settingsAt, setSettingsAt] = useState<{ section: string; n: number } | null>(null);

  useEffect(syncGameLanguage, []);
  const game = games.find((g) => g.current) ?? games[0] ?? defaultGame;
  const [reprepareFor, setReprepareFor] = useState<Game | null>(null);
  const ctr = is3ds(game);
  useEffect(resetMobileScroll, [page, game.id]);
  const [note, setNote] = useState<Note | null>(null);
  const mods = useMods({
    shown: page === "mods" || page === "randomizer", gameId: game.id, games, setNote,
    openGame: (id) => pickGameRef.current(id, true), addCartridge: (what) => addCartridge(what),
  });
  const { saves, save, actions: saveActions, ...saved } = useSaves({ page: page === "saves" || page === "home" ? page : null, game, setNote });
  const { phase: playPhase, lifecycle: gameLaunch } = useGameLaunch((fresh, edition) => {
    // The local launch carries its original edition; a recovered activity
    // has no fresh-save hint, so use the ordinary read-after-game path.
    saved.readAfterGame(!edition || edition === game.id ? fresh : null);
    void reloadGames();
  });
  const running = launchBusy(playPhase);
  // No cartridge given yet (the first run): the game picker and the home page stay neutral
  // instead of showing the version picked by default.
  const noGame = !games.some((g) => g.ready);
  // The Randomizer only knows some cartridges: with another one, its page gives way to the mods.
  const randomizer = !!randomizerFor(game);
  const toolState = tableToolState(game, android, inventoryUnknown);
  useEffect(() => { if (page === "randomizer" && games.length && !randomizer) setPage("mods"); }, [page, games.length, randomizer]);
  // A menu closed from the keyboard or the controller: back on the button it came from.
  const opener = useRef<HTMLElement | null>(null);
  const toggleMenu = (m: Exclude<Menu, null>) => {
    if (!menu) opener.current = document.activeElement as HTMLElement | null;
    setMenu(menu === m ? null : m);
  };
  useEffect(() => {
    if (menu) return;
    if (opener.current?.isConnected && (!document.activeElement || document.activeElement === document.body)) opener.current.focus();
    opener.current = null;
  }, [menu]);
  // Desktop intentionally has one shared gallery; Android has one private
  // snapshot per edition. A late read cannot display or act on another folder.
  const galleryScope = android ? game.id : "desktop";
  const [galleryReads] = useState(() => galleryReadGate(galleryScope));
  galleryReads.select(galleryScope);
  const [shotBook, setShotBook] = useState<{ scope: string; items: Shot[]; phase: "loading" | "ready" | "unknown" }>({
    scope: galleryScope, items: [], phase: "loading",
  });
  const reloadShots = useCallback(async (code: string) => {
    const scope = android ? code : "desktop";
    const token = galleryReads.begin(scope);
    if (!token) return false;
    const current = () => galleryReads.current(token);
    const mark = (phase: "loading" | "unknown") => setShotBook((prev) => ({
      scope, items: prev.scope === scope ? prev.items : [], phase,
    }));
    if (android && !picker.verified()) { mark("unknown"); return false; }
    mark("loading");
    try {
      const items = await loadShots(code);
      if (!current()) return false;
      if (android && !picker.verified()) { mark("unknown"); return false; }
      setShotBook({ scope, items, phase: "ready" });
      return true;
    } catch {
      if (current()) mark("unknown");
      return false;
    }
  }, [android, picker, galleryReads]);
  const refreshGallery = (code: string) => {
    if (android && !picker.verified()) {
      void reloadGames().then((ok) => { if (ok) void reloadShots(code); });
    } else void reloadShots(code);
  };
  const shots = shotBook.scope === galleryScope ? shotBook.items : [];
  const galleryPhase = inventoryUnknown ? "unknown" : shotBook.scope === galleryScope ? shotBook.phase : "loading";
  useEffect(() => { if (page === "gallery") void reloadShots(game.id); }, [page, galleryScope, game.id, inventoryUnknown, reloadShots]);
  // The game's logs and the bug report (Settings › Advanced, the footer): the logs window opened
  // from the report joins the log chosen to it.
  const [report, setReport] = useState<{ log?: LogFile | null; draft?: ReportDraft } | null>(startTool === "report" && toolParams.get("bug") !== "filled" ? {} : null);
  useEffect(() => { if (startTool === "report" && toolParams.get("bug") === "filled") void mockReportDraft().then((draft) => setReport({ draft })); }, []);
  const [logs, setLogs] = useState<{ start?: string } | null>(startTool === "logs" ? {} : null);
  const fail = (e: unknown) => setNote({ text: errorText(e, t), error: true });
  useEffect(() => { settingsDamaged().then((e) => { if (e) setNote({ text: errorText(e, t), error: true, durationMs: 15000 }); }).catch(() => {}); }, []);
  // Is the game ready? Otherwise the home page shows the first launch or the preparation.
  const [ready, setReady] = useState<Readiness | null>(null);
  const readinessRevision = useRef(0);
  // The version's full title, in its region's language ("Inazuma Eleven 2: Firestorm"), and its region.
  const fullTitle = `${cartridgeTitle(game, "full", t)} · ${game.region}`;
  useEffect(() => { discordText(t("discord.inLauncher"), fullTitle, [t("discord.buttonServer"), t("discord.buttonGet")]).catch(() => {}); }, [t, i18n.language, fullTitle]);
  useEffect(() => {
    const revision = ++readinessRevision.current;
    readiness().then((r) => { if (revision === readinessRevision.current) setReady(r); })
      .catch(() => { if (revision === readinessRevision.current) setReady(null); });
  }, []);
  // The add-cartridge dialog (open: what it was opened for). In the browser, "?add" (or
  // "?add=ie2") opens it (screenshots).
  const [addFor, setAddFor] = useState<AddFor | null>(() => { const a = new URLSearchParams(location.search).get("add"); return a === null ? null : { family: a || undefined }; });
  // Another version: its saves, mods, pictures and state (the preparation may have chosen it too).
  const readSaves = saved.readVersion, reloadMods = mods.reload;
  const versionChanged = useCallback(() => {
    const listed = reloadGames();
    syncGameLanguage();
    reloadArt();
    if (!android) void musicPlayer.load();
    readSaves();
    void reloadMods().catch(() => {});
    return listed;
  }, [reloadGames, readSaves, reloadMods, android]);
  // Ready, unless the cartridge was another game's than the kit's (noGameKit): the Rust side says.
  const onReady = (p: Prep) => {
    const revision = ++readinessRevision.current;
    if (android) { setReady(null); musicAssociation.current++; }
    const listed = versionChanged();
    // A cartridge just added: the version it was recognised as (the Rust side chose it).
    Promise.all([readiness(), listed]).then(([r, listedOk]) => {
      if (revision !== readinessRevision.current) return;
      setReady(r);
      const g = currentGame();
      if (r === "ready" && (!android || listedOk)) setNote({ text: p.adding && g ? t("cartridges.ready", { game: versionLabel(g) }) : t("prep.ready") });
    }).catch(() => { if (revision === readinessRevision.current) setReady(null); });
  };
  const onRefresh = useCallback(() => {
    const revision = ++readinessRevision.current;
    if (isAndroidLauncher()) setReady(null);
    readiness().then((r) => { if (revision === readinessRevision.current) setReady(r); })
      .catch(() => { if (revision === readinessRevision.current) setReady(null); });
    versionChanged();
  }, [versionChanged]);
  const mobile = useMobileTransfer(onRefresh);
  // The preparation, whatever started it (the drop zone, the « Add a cartridge » dialog, a
  // rebuild): one progress and one Cancel, on the home page.
  const prep = usePreparation({
    ready: onReady,
    // A failure: the preparation page says it, unless the version shown is still ready (a
    // cartridge added beside it): then a message says it and the home page stays.
    failed: (error) => {
      const revision = ++readinessRevision.current;
      if (android) setReady(null);
      versionChanged();
      readiness().then((r) => {
        if (revision !== readinessRevision.current) return;
        setReady(r);
        if (r === "ready") { setNote({ text: errorText(error, t), error: true }); prep.clearError(); }
      }).catch(() => { if (revision === readinessRevision.current) setReady(null); });
    },
    // Android preserves useful preparation work; desktop undoes the incomplete preparation.
    cancelled: (p) => { onRefresh(); setNote({ text: t(isAndroidLauncher() ? "prep.mobileStopped" : p.adding ? "cartridges.cancelled" : "prep.cancelled") }); },
    recovered: onRefresh,
  });
  // Unknown is not ready. Never offer Play before the actual readiness/status is verified.
  const effectiveReady = android && ready === "ready" && !game.ready ? "needsCartridge" : ready;
  const prepping = ready !== "ready" || prep.busy || prep.unknown || inventoryUnknown || effectiveReady !== "ready";
  /** "Firestorm · EU · English": a version's name, region and language. */
  const versionLabel = (v: Game) => [gameName(t, v), v.region, cartridgeLanguages(v.languages)].filter(Boolean).join(" · ");
  /** Plays a version; true once it is the one played (false: another was chosen since, or it was refused). */
  const pickGame = (id: string, stay = false): Promise<boolean> => {
    if (onlineLocked.current) return Promise.resolve(false);
    setMenu(null);
    if (gameLaunch.busy()) return Promise.resolve(false);
    if (prep.busy || prep.unknown || inventoryUnverified()) { setPage("home"); setNote({ text: t(prep.unknown || inventoryUnverified() ? "prep.checkingText" : "cartridges.busy") }); return Promise.resolve(false); }
    if (!stay) soloGame.current = null;
    // Compared with the version last chosen, not with this render's (it may be older).
    const chosen = picker.choose(id);
    if (!chosen) return Promise.resolve(true);
    const revision = ++readinessRevision.current;
    if (android) setReady(null);
    return chosen.then((latest) => {
      // What the preparation page says is about the version shown until now.
      prep.clearError();
      const now = games.find((g) => g.id === id);
      if (latest && !stay && now && !motionReduced()) setSwitched((s) => ({ edition: editionOf(now), n: (s?.n ?? 0) + 1 }));
      versionChanged();
      return readiness().then((r) => { if (latest && picker.shown() === id && revision === readinessRevision.current) { setReady(r); if (!stay) setPage(modeRef.current === "multi" ? "online" : "home"); } return latest && picker.shown() === id && revision === readinessRevision.current; })
        .catch((e) => { if (revision === readinessRevision.current) setReady(null); throw e; });
    }).catch((e) => {
      if (android && revision === readinessRevision.current) {
        // A refused selection leaves the prior edition in place; verify its
        // readiness again rather than leaving the launcher frozen at checking.
        readiness().then((r) => { if (revision === readinessRevision.current) setReady(r); })
          .catch(() => { if (revision === readinessRevision.current) setReady(null); });
      }
      fail(e); return false;
    });
  };
  /** The fade of the version just chosen, while it plays. */
  const [switched, setSwitched] = useState<{ edition: Edition; n: number } | null>(null);
  const pickGameRef = useRef(pickGame);
  pickGameRef.current = pickGame;
  /** The Multiplayer side needed another cartridge by itself: Solo takes its own back. */
  const pickForOnline = useCallback((id: string) => {
    soloGame.current ??= picker.shown() ?? null;
    pickGameRef.current(id, true);
  }, [picker]);
  useEffect(() => {
    const id = soloGame.current;
    if (mode !== "solo" || !id) return;
    soloGame.current = null;
    pickGameRef.current(id, true);
  }, [mode]);
  // The region in use of each game is the one played last.
  useEffect(() => { if (game.ready && games.length) rememberRegion(game); }, [game, games.length]);
  /** Opens the dialog that lists the cartridges taken; the file chosen is recognised and filed
   *  under its own version, whatever it was added for. */
  const addCartridge = (what: AddFor = {}) => {
    if (onlineLocked.current) return;
    setMenu(null);
    // One preparation at a time: the home page shows the one running.
    if (gameLaunch.busy()) return;
    if (prep.busy || prep.unknown || inventoryUnverified()) { setPage("home"); setNote({ text: t(prep.unknown || inventoryUnverified() ? "prep.checkingText" : "cartridges.busy") }); return; }
    setAddFor(what);
  };
  /** The file chosen in the dialog: the same preparation as a cartridge dropped on the home
   *  page, which shows its progress; any version is welcome, filed under its own. */
  const choosingCartridge = useRef(false);
  const currentPrep = useRef(prep);
  currentPrep.current = prep;
  const chooseCartridge = () => {
    if (gameLaunch.busy() || choosingCartridge.current || prep.busy || prep.unknown || inventoryUnverified()) return;
    choosingCartridge.current = true;
    const what = addFor;
    setAddFor(null);
    pickCartridge().then((p) => {
      if (!p) return;
      if (currentPrep.current.busy || currentPrep.current.unknown || inventoryUnverified()) { setNote({ text: t("cartridges.busy") }); return; }
      setPage("home");
      currentPrep.current.start(p, { any: true, asked: what ?? {} });
    }).catch(fail).finally(() => { choosingCartridge.current = false; });
  };
  /** Opt-in replacement: warn first, choose the original exact edition,
   * and recheck selection after the asynchronous document picker. */
  const chooseReprepare = () => {
    const target = reprepareFor;
    setReprepareFor(null);
    if (!target || !canReprepare(target, isAndroidLauncher()) || choosingCartridge.current
      || !reprepareSelectionMatches(target.id, picker.shown(), prep.busy || prep.unknown || running || linking || !!mobile.active || inventoryUnverified())) return;
    choosingCartridge.current = true;
    pickCartridge().then((path) => {
      if (!path) return;
      if (!reprepareSelectionMatches(target.id, picker.shown(), currentPrep.current.busy || currentPrep.current.unknown || inventoryUnverified())) {
        setNote({ text: t("errors.prepare.wrongReprepareEdition"), error: true }); return;
      }
      setPage("home");
      currentPrep.current.start(path, { any: false, reprepareCode: target.id });
    }).catch(fail).finally(() => { choosingCartridge.current = false; });
  };
  // Updates: the downloaded kit rebuilds the game (the home page shows the preparation).
  const upd = useUpdates();
  const updateAll = () => upd.runAll(() => { onRefresh(); void upd.refresh(true); });
  // What's new opened before any check (the automatic check may be off): it checks now.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { if (news && !upd.status && !upd.checking) upd.refresh(false).catch(() => {}); }, [news]);
  const kitSetup = {
    running: upd.running, error: upd.error,
    onDownload: () => { upd.run("kit").then((ok) => { if (ok) { onRefresh(); void upd.refresh(true); } }); },
  };
  // Inazuma Eleven 3 without its kit: is the 3DS kit published? Asked when that page shows; its
  // download is offered, never started on its own (updates.rs, update_kit_3ds).
  const [kit3ds, setKit3ds] = useState<Kit3dsStatus | null>(null);
  // Without its kit, "Coming soon" in the game list until that kit is published (cartridges.ts); a
  // portable copy only learns it from the game's page.
  const kit3dsOut = kit3dsPublished(upd.status) || !!kit3ds?.offer;
  const listed = useMemo(() => (kit3dsOut ? games.map((g) => (isComingSoon(g) ? { ...g, kitPublished: true } : g)) : games), [games, kit3dsOut]);
  const k3Page = ready === "noGameKit" && isComingSoon(game);
  useEffect(() => {
    if (!k3Page) return;
    let alive = true;
    kit3dsStatus().then((s) => { if (alive) setKit3ds(s); }).catch(() => {});
    return () => { alive = false; };
  }, [k3Page]);
  // The last update asked from that page was the 3DS kit's: its error is shown there.
  const [k3Asked, setK3Asked] = useState(false);
  const kit3dsSetup = {
    status: kit3ds,
    running: upd.running?.target === "kit3ds" ? upd.running : null,
    error: k3Asked && !upd.running ? upd.error : null,
    onDownload: () => {
      setK3Asked(true);
      upd.run("kit3ds").then((ok) => { if (ok) { setK3Asked(false); onRefresh(); void upd.refresh(true); } });
    },
  };
  const [importingInstall, setImportingInstall] = useState(false);
  const onImportInstall = () => {
    setImportingInstall(true);
    return importInstall().then((r) => {
      if (!r) return;
      setNote({ text: t("settings.importInstall.done", { ...r }), error: r.failed > 0, durationMs: 12000 });
      return Promise.allSettled([saved.reload(), mods.reload(), reloadShots(game.id)]);
    }).catch(fail).finally(() => setImportingInstall(false));
  };

  const [linking, setLinking] = useState(false);
  const linkRunning = useRef(false);
  const linkBlocked = running || prepping || !!mobile.active;
  const cartridgeLink: MobileCartridgeLink | undefined = mobile.available && game.ready && ready === "ready" && !noGame ? {
    game, busy: linking, disabled: linkBlocked,
    onLink: () => {
      if (gameLaunch.busy() || linkRunning.current || linkBlocked || inventoryUnverified()) return;
      linkRunning.current = true;
      setLinking(true);
      linkMobileCartridge(game.id).then((linked) => {
        if (linked) { musicAssociation.current++; onRefresh(); setNote({ text: t("mobileCartridge.linked") }); }
      }).catch(fail).finally(() => { linkRunning.current = false; setLinking(false); });
    },
  } : undefined;
  const [confirmOnlineClose, setConfirmOnlineClose] = useState(false);
  const onlineCloseOpen = useRef(false);
  onlineCloseOpen.current = confirmOnlineClose;
  useEffect(() => {
    if (!inTauri || isAndroidLauncher()) return;
    let alive = true;
    let off: (() => void) | null = null;
    void listen("online-close-requested", () => { if (alive) setConfirmOnlineClose(true); })
      .then((f) => { if (alive) off = f; else f(); }).catch(() => {});
    return () => { alive = false; off?.(); };
  }, []);
  // The game's music in the launcher, silent while the game runs.
  useMusicPause(running);
  const [playError, setPlayError] = useState<unknown>(null);
  // A new game asked while saves exist: the game gets a new save file (Rust `game::new_save`),
  // which is chosen once the game closes.
  const [confirmNew, setConfirmNew] = useState<string | null>(null);
  // A save made by another cartridge (another region, the other half of IE2) is never started
  // silently: it asks first, and « Play anyway » forces it (the Rust side checks it too).
  const [otherSave, setOtherSave] = useState<{ save: Save; edition: string } | null>(null);
  const [dontAsk, setDontAsk] = useState(false);
  const start = (id?: string, force = false, expectedCode = game.id) => {
    if (prepping || inventoryUnverified()) { setPage("home"); return; }
    if (gameLaunch.busy() || linking || !!mobile.active) return;
    if (expectedCode !== game.id || picker.shown() !== expectedCode) {
      setPlayError(t("errors.game.editionChanged")); return;
    }
    const chosen = id ? saves?.find((x) => x.id === id) : undefined;
    if (!force && saved.warnOther && chosen && isOtherVersion(chosen, expectedCode)) {
      setDontAsk(false); setOtherSave({ save: chosen, edition: expectedCode }); return;
    }
    const launch = gameLaunch.begin(expectedCode);
    if (!launch) return;
    setPlayError(null);
    startGame(id, force, expectedCode).then((used) => {
      // The reply only acknowledges the request; native status decides
      // whether the activity/child is actually still open.
      gameLaunch.settle(launch, inTauri, !id ? used : null);
      // The Inazuma Eleven 3 save played takes the edition's folder.
      if (ctr && inTauri) void saved.reload(id ? used ?? undefined : undefined).catch(() => {});
    }).catch((e) => {
      gameLaunch.settle(launch, false, null);
      if (chosen && errorCode(e) === "saves.otherVersion") {
        setDontAsk(false); setOtherSave({ save: chosen, edition: expectedCode });
      } else setPlayError(e ?? "?");
    });
  };
  const importSave = () => { setMenu(null); saveActions.onImport(); };
  const play = () => { if (saves) start(save?.id); };
  const askNewGame = () => { if (!gameLaunch.busy()) setConfirmNew(game.id); };
  const newGame = () => {
    const expected = confirmNew;
    setConfirmNew(null); setMenu(null); setPage("home");
    if (expected) start(undefined, false, expected);
  };

  // The button icons are also the game's setting: its pause menu may have changed them. Read at
  // startup and when the game closes.
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    const read = () => { gameSettings().then((g) => { if (alive) takeGameChoice(g["ui.button_icons"]); }).catch(() => {}); };
    read();
    if (!inTauri) return () => { alive = false; };
    void listen("game-exited", () => { if (alive) read(); }).then((f) => { if (alive) off = f; else f(); }).catch(() => {});
    return () => { alive = false; off?.(); };
  }, []);

  // The cartridges' icons read in the background at startup (art.rs): the game menu shows them.
  useEffect(() => {
    if (!inTauri) return;
    let alive = true;
    let off: (() => void) | undefined;
    void listen("art-ready", () => { if (alive) void reloadGames(); }).then((f) => { if (alive) off = f; else f(); }).catch(() => {});
    return () => { alive = false; off?.(); };
  }, [reloadGames]);

  // A game that stopped as soon as it started (kit_trial.rs): what to try, the version before, a report.
  const [failedStart, setFailedStart] = useState<FailedStart | null>(mockFailedStart);
  useEffect(() => {
    if (!inTauri) return;
    let alive = true;
    let off: (() => void) | undefined;
    failedStartBefore().then((f) => { if (alive && f) setFailedStart(f); }).catch(() => {});
    void listen<FailedStart>("game-failed-start", (e) => { if (alive) setFailedStart(e.payload); }).then((f) => { if (alive) off = f; else f(); }).catch(() => {});
    return () => { alive = false; off?.(); };
  }, []);
  // After an update (appimage.rs): this page is there, then it stays; or the version before is back.
  useEffect(() => {
    let alive = true;
    pageUp().then((version) => { if (alive && version) setNote({ text: t("settings.updates.wentBack", { version }), durationMs: 20000, error: true }); }).catch(() => {});
    const timer = window.setTimeout(() => void pageSettled().catch(() => {}), 10_000);
    return () => { alive = false; window.clearTimeout(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // A 3DS copy whose own sums are wrong: read once, when the game is ready and nothing else works the disk. Not on
  // Android yet: never timed on a phone.
  const [damaged, setDamaged] = useState<string | null>(null);
  const readCopy = ready === "ready" && ctr && !android && !prep.busy && !prep.unknown && !running ? game.id : null;
  useEffect(() => {
    if (!readCopy) return;
    let alive = true;
    const timer = window.setTimeout(() => damagedCopy(readCopy).then((act) => {
      if (act === "rebuild") onRefresh();
      else if (alive && act === "tell") setDamaged(readCopy);
    }).catch(() => {}), 2000);
    return () => { alive = false; window.clearTimeout(timer); };
  }, [readCopy, onRefresh]);
  const damagedRef = useRef(damaged);
  damagedRef.current = damaged;
  const closeDamaged = useCallback(() => {
    if (damagedRef.current) void damagedCopyTold(damagedRef.current).catch(() => {});
    setDamaged(null);
  }, []);
  const makeReport = (code: string, error?: string) => {
    crashReport(code, error).then((file) => setNote({ text: t("failedStart.made", { file }), durationMs: 15000 })).catch(fail);
  };
  const goBack = (code: string) => {
    setFailedStart(null);
    kitGoBack(code).then((version) => {
      setNote({ text: t("failedStart.back", { version }), durationMs: 10000 });
      setPage("home");
      onRefresh();
      void upd.refresh(true).catch(() => {});
    }).catch(fail);
  };

  // A friend clicked "Join" on this player's Discord presence: no multiplayer yet (discord.rs).
  useEffect(() => {
    if (!inTauri) return;
    let alive = true;
    let off: (() => void) | undefined;
    void listen("discord-join", () => { if (alive) setNote({ text: t("discord.join") }); }).then((f) => { if (alive) off = f; else f(); }).catch(() => {});
    return () => { alive = false; off?.(); };
  }, [t]);

  // Esc (B) closes what is open (Logs before Report, Restore confirm before Backups), Q / E
  // (LB / RB) change tab when no dialog or menu is open (lib/nav.ts); Ctrl K searches.
  const logsOpen = useRef(false);
  logsOpen.current = !!logs;
  const savedRef = useRef(saved);
  savedRef.current = saved;
  const modsRef = useRef(mods);
  modsRef.current = mods;
  // Something drawn over the page (a menu, a dialog, the search): Back closes it first.
  const overlayOpen = useRef(false);
  const otherOverlay = !!(report || addFor || search || menu || news || confirmNew || confirmOnlineClose || reprepareFor || failedStart || saved.open || mods.open);
  // It waits for its turn: under another dialog it would be closed unread.
  const showDamaged = !!damaged && !otherOverlay && !logs && !linking;
  const damagedShown = useRef(false);
  damagedShown.current = showDamaged;
  overlayOpen.current = otherOverlay || showDamaged;
  const back = useCallback(() => {
    if (onlineCloseOpen.current) { setConfirmOnlineClose(false); return; }
    if (logsOpen.current) { setLogs(null); return; }
    if (savedRef.current.open) { savedRef.current.close(); return; }
    if (damagedShown.current) { closeDamaged(); return; }
    if (overlayOpen.current) {
      setReport(null); setAddFor(null); setSearch(false); setMenu(null); setNews(false); setConfirmNew(null); setReprepareFor(null); setFailedStart(null); modsRef.current.close();
      return;
    }
    // Nothing open: Back leaves a text field, then a settings panel for its list of sections,
    // then goes back to the side's home page, like the hint at the bottom promises.
    const at = document.activeElement;
    if (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement || at instanceof HTMLSelectElement) { at.blur(); return; }
    if (at instanceof HTMLElement && at.closest(".page.settings .opts")) {
      document.querySelector<HTMLElement>(".page.settings .side-menu .sk.on")?.focus();
      return;
    }
    const home: PageId = modeRef.current === "multi" ? "online" : "home";
    setPage(home);
  }, [closeDamaged]);
  const tab = useCallback((step: 1 | -1) => {
    setMenu(null);
    const list = pagesOf(modeRef.current, randomizer);
    setPage((p) => list[(list.findIndex(([id]) => id === p) + step + list.length) % list.length][0]);
  }, [randomizer]);
  const toggleMode = useCallback(() => { if (online) setMode(modeRef.current === "solo" ? "multi" : "solo"); }, [online, setMode]);
  useNavigation(back, tab, toggleMode);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (navigationPaused()) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        if (blockingDialogOpen()) return;
        e.preventDefault();
        setMenu(null);
        setSearch((v) => !v);
        return;
      }
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.code === "KeyQ" || e.code === "KeyE") { const step = e.code === "KeyE" ? 1 : -1; if (!pageSide(step) && !modalOpen()) tab(step); }
      // M switches between Solo and Multiplayer.
      if (e.code === "KeyM" && !modalOpen()) toggleMode();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [back, tab, toggleMode]);

  const searchItems = useSearchItems({
    mode, online, randomizer, game, games, saves, mods: mods.mods, langs, canStart: `${ready}${running}`,
    go: (p) => setPage(p), goSettings: (section) => { setPage("settings"); setSettingsAt((a) => ({ section, n: (a?.n ?? 0) + 1 })); },
    play: () => play(), newGame: () => askNewGame(), importSave, installMod: () => mods.install(), openNews: () => setNews(true),
    setMode, pickSave: saved.pick, pickGame, addCartridge,
  });
  // The wiki's records too, read from the cartridge once the search is open.
  const openWiki = useCallback((to: WikiTarget) => { setWikiAt({ game: game.id, to }); setPage("wiki"); }, [game.id]);
  // A record of another of the player's games: that game is the one played from then on, as when it is chosen in the menu.
  const visitWiki = useCallback((id: string, to: WikiTarget) => { void pickGameRef.current(id, true).then((done) => { if (done) { setWikiAt({ game: id, to }); setPage("wiki"); } }); }, []);
  const otherGames = useMemo(() => games.filter((g) => g.ready && g.id !== game.id), [games, game.id]);
  const openEditor = useCallback((to: EditorTarget) => { setEditorAt({ game: game.id, to }); setPage("editor"); }, [game.id]);
  useEffect(() => { if (page !== "wiki") setWikiAt(null); if (page !== "editor") setEditorAt(null); }, [page]);
  const wikiItems = useWikiItems(wikiOffered && search && mode === "solo" && !noGame && game.ready ? game.id : null, openWiki);
  const allItems = useMemo(() => [...searchItems, ...wikiItems], [searchItems, wikiItems]);

  const solo = mode === "solo";
  const home = solo && page === "home";
  const go = (p: PageId) => {
    if ((!multiplayerOffered || isAndroidLauncher()) && !pages.some(([id]) => id === p)) return;
    setPage(p); setMenu(null);
  };
  // The pages of a tab share the row under the title bar: the chosen one is their title.
  const ways: ModsWays = { randomizer, onPage: go, onEditor: (tab) => openEditor({ tab }) };
  const grouped = siblingsOf(page, mode, randomizer).length > 0;
  const saveMenu = (at?: CSSProperties) => menu === "save" && saves && save && <SaveMenu saves={saves} current={save.id} game={game.id} at={at}
    onPick={(id) => { saved.pick(id); setMenu(null); }} onNew={at || running ? undefined : () => { setMenu(null); askNewGame(); }} onManage={() => go("saves")} onImport={importSave} />;
  const homeProps = { game, running, playPhase, error: playError, onPlay: play };
  // One library instance. Ready home actions come first in the actual reading/focus order;
  // when preparation is pending, keep the same cartridge context before the preparation panel.
  const homeLibrary = <>
      {home && (!prepping || inventoryUnknown) && !noGame && <MobileLibrary games={games} current={game.id} disabled={inventoryUnknown || running} onPick={(id) => void pickGame(id)} onAdd={() => addCartridge({})} link={cartridgeLink} />}
      {home && !prep.busy && !prep.unknown && <MobilePreparationState game={game} disabled={running || linking || !!mobile.active || ready === null || inventoryUnknown}
        onReprepare={() => setReprepareFor(game)} />}
  </>;
  // Above the pages' tabs where there are some, else at the top of the page.
  const previewNote = !inTauri && <p className="mobile-preview">{t("app.preview")}</p>;
  return (
    <div className={`app${home ? " is-home" : ""}${solo ? "" : " mode-multi"}${grouped ? " grouped" : ""}${modeAnim ? ` mode-anim to-${modeAnim}` : ""}`}>
      <Backdrop className={`backdrop${home ? "" : " banner"}`} banner={!home} neutral={noGame} />
      <div className={`speed${home ? "" : " banner"}`} />
      {switched && <SwitchEffect key={switched.n} edition={switched.edition} onEnd={() => setSwitched(null)} />}
      <TitleBar game={game} noGame={noGame} inventoryUnknown={inventoryUnknown} page={page} onPage={go} requests={hub.requests} menu={menu} music={music}
        onGame={() => toggleMenu("game")} onSupport={() => toggleMenu("support")} onMusic={() => toggleMenu("music")} onLanguage={() => toggleMenu("lang")} onSearch={() => { setMenu(null); setSearch(true); }} mode={mode} modeLocked={hub.busy} onMode={online ? setMode : undefined} />
      {grouped && previewNote}
      <SubNav page={page} mode={mode} randomizer={randomizer} onPage={go} />

      <main className="main" aria-label={t(pageLabel(page, mode))}>
      {!grouped && previewNote}
      {playPhase === "unknown" && <div className="msg-err inventory-err" role="alert">
        {t("home.launchUnknown")} <Sk size="sm" icon="refresh" onClick={() => void gameLaunch.reconcile()}>{t("home.launchRetry")}</Sk>
      </div>}
      {playPhase === "failed" && playError == null && !otherSave && <p className="msg-err inventory-err" role="alert">{t("home.launchFailed")}</p>}
      {playPhase === "unconfirmed" && <p className="msg-err inventory-err" role="status">{t("home.launchUnconfirmed")}</p>}
      {prepping && homeLibrary}
      {home && inventoryUnknown && inventory.phase === "unknown" && <p className="msg-err inventory-err" role="alert">{errorText(inventory.error ?? t("errors.game.inventoryUnavailable"), t)}</p>}
      {prepping && <Preparation visible={home} state={effectiveReady ?? "needsCartridge"} readinessUnknown={ready === null || inventoryUnknown} onRetry={onRefresh} onPickError={fail} game={game} asks={games.some((g) => g.ready && g.id !== game.id)} cartridges={listed} prep={prep} returning={!!saves?.length} onImportInstall={onImportInstall} importingInstall={importingInstall} onOpenLogs={() => setLogs({})} onReport={(error) => makeReport(game.id, error)} kit={kitSetup} kit3ds={kit3dsSetup} />}
      {!solo && <LazyPage quiet={page === "settings"}><Multiplayer page={page as MultiPageId} game={game} games={games} running={running} busy={hub.busy} status={account} onPage={setPage}
        onPick={(id) => pickGame(id, true)} onAuto={pickForOnline} onAdd={addCartridge} onRefresh={refreshAccount} onState={setHub} /></LazyPage>}
      {solo && save && (<>
        {home && !prepping && <Home {...homeProps} save={save} damaged={saved.damaged} onRepair={saved.repair} menu={saveMenu()} onChange={() => toggleMenu("save")} />}
        {page === "saves" && <LazyPage><Saves damaged={saved.damaged} onRepair={saved.repair} game={game} saves={saves!} current={save.id} running={running} playPhase={playPhase} onPick={saved.pick} onPlay={play} onNew={() => askNewGame()} actions={{ ...saveActions, onImport: importSave }}
          deleted={saved.deleted} states={saved.states} onFiles={saved.openFiles} /></LazyPage>}
        {page === "achievements" && <LazyPage><Achievements game={game} list={achievementsFor(save, game.game)} save={save} menuOpen={menu === "save"} onSave={() => toggleMenu("save")} /></LazyPage>}
      </>)}
      {solo && saves && !save && (<>
        {home && !prepping && <HomeNew {...homeProps} quick={saved.usableStates} onQuick={() => saved.openFiles("states")} damaged={saved.damaged} onRepair={saved.repair} deleted={saved.deleted} onImport={importSave} onDeleted={() => saved.openFiles("deleted")} />}
        {page === "saves" && ctr && <LazyPage><NoSave3ds quick={saved.usableStates} damaged={saved.damaged} onRepair={saved.repair} game={game} running={running} playPhase={playPhase} onPlay={play} onImport={importSave}
          deleted={saved.deleted} states={saved.states} onFiles={saved.openFiles} /></LazyPage>}
        {page === "achievements" && ctr && <LazyPage><Achievements game={game} list={achievementsFor(undefined, game.game)} menuOpen={false} /></LazyPage>}
        {["saves", "achievements"].includes(page) && !ctr && <NoSave damaged={saved.damaged} quick={saved.usableStates} onQuick={() => saved.openFiles("states")} onRepair={saved.repair} running={running} playPhase={playPhase} error={playError} deleted={saved.deleted} onNew={play} onImport={importSave} onDeleted={() => saved.openFiles("deleted")} />}
      </>)}
      {!prepping && homeLibrary}
      {home && !mobile.active && <MobileTransfer transfer={mobile} disabled={prep.busy || prep.unknown || running || linking || inventoryUnknown} />}
      {page === "gallery" && <LazyPage><Gallery key={galleryScope} gameCode={game.id} shots={shots} phase={galleryPhase} onNote={setNote} onChanged={() => refreshGallery(game.id)} /></LazyPage>}
      {(page === "mods" || page === "randomizer") && <LazyPage><Mods key={game.id} gameCode={game.id} ways={ways} mods={mods.mods} onToggle={mods.toggle} onInstall={mods.install} onUninstall={mods.uninstall} onMove={mods.move} onExport={mods.share}
        deleted={mods.deleted} onDeleted={mods.openDeleted}
        randomizer={page === "randomizer"} ie3={isIe3(game)} toolState={toolState} cartridgeLink={cartridgeLink} onPrepare={() => go("home")} onError={(e) => { fail(e); if (errorCode(e) === "editor.cartridgeNotLinked") onRefresh(); }}
        onRandomized={(r) => { if (currentGame()?.id !== game.id) return; void mods.reload().catch(() => {}); setNote({ text: t("randomizer.done", { name: r.name }) }); }} /></LazyPage>}
      {page === "wiki" && <LazyPage><Wiki key={game.id} game={game} others={otherGames} onVisit={visitWiki} open={wikiAt?.game === game.id ? wikiAt.to : null} onEdit={solo && toolState === "ready" ? openEditor : undefined} /></LazyPage>}
      {page === "editor" && <LazyPage><Editor key={game.id} ways={ways} game={game} toolState={toolState} cartridgeLink={cartridgeLink} onPrepare={() => go("home")} chosenSave={ctr ? null : save} running={running} onNote={setNote} open={editorAt?.game === game.id ? editorAt.to : null} /></LazyPage>}
      {page === "settings" && <LazyPage><Settings key={`${mode}-${settingsAt?.n ?? 0}`} multi={!solo} game={noGame ? undefined : game} open={settingsAt?.section} onNote={setNote} onNews={() => setNews(true)}
        onRebuild={async () => {
          if (isAndroidLauncher()) {
            if (canReprepare(game, true) && !prep.busy && !prep.unknown && !running && !linking && !mobile.active && !inventoryUnverified())
              setReprepareFor(game);
            else setNote({ text: t("errors.prepare.statusUnavailable"), error: true });
          } else { await rebuildGame(); setPage("home"); onRefresh(); }
        }} onLogs={() => setLogs({})} cartridgeLink={solo ? cartridgeLink : undefined} /></LazyPage>}
      </main>
      {mobile.active && <MobileTransfer transfer={mobile} disabled />}
      {linking && <MobileCartridgeBusy />}
      <MobileNav page={page} mode={mode} requests={hub.requests} onPage={go} />

      <Footer hints={page === "home" && prepping ? hintsPrep
        : ctr && page === "saves" ? hints3dsSaves
        : (page === "saves" || page === "achievements") && saves?.length === 0 ? hints3dsSaves
          : (page === "gallery" && shots.length === 0) || (page === "mods" && mods.mods.length === 0) ? hintsEmpty
            : page === "online" && !hub.ready ? multiHints
              : hints[page]} update={upd.available ?? undefined} support={menu === "support"} onClose={() => setMenu(null)} onNews={() => { setMenu(null); setNews(true); }} onReport={() => { setMenu(null); setReport({}); }} />

      {(menu || news) && <div className="veil" onClick={() => { setMenu(null); setNews(false); }} />}
      {search && <><div className="veil" onClick={() => setSearch(false)} /><Search items={allItems} onClose={() => setSearch(false)} /></>}
      {page === "achievements" && saveMenu({ right: 44, top: 148 })}
      {menu === "music" && <MusicMenu />}
      {menu === "lang" && <LangMenu langs={langs} current={i18n.language} onPick={(c) => { setLanguage(c); setMenu(null); }}
        onCredits={solo ? () => { setMenu(null); setPage("settings"); setSettingsAt((a) => ({ section: "about", n: (a?.n ?? 0) + 1 })); } : undefined} />}
      {menu === "game" && <GameMenu games={solo ? listed : listed.filter((g) => onlineGameOf(g.id))} current={noGame ? "" : game.id} onPick={pickGame} onAdd={addCartridge} />}
      {addFor && <>
        <div className="veil" onClick={() => setAddFor(null)} />
        <AddCartridge games={listed} asked={addFor} onChoose={chooseCartridge} onClose={() => setAddFor(null)} />
      </>}
      {otherSave && <>
        <div className="veil" onClick={() => setOtherSave(null)} />
        <Confirm safe title={t("saves.otherVersionTitle")} ok={t("saves.playAnyway")}
          onOk={() => { const { save: chosen, edition } = otherSave; setOtherSave(null); if (edition === game.id && dontAsk) saved.stopAsking(); start(chosen.id, true, edition); }} onCancel={() => setOtherSave(null)}
          text={t(ctr ? "saves.otherVersionText3ds" : "saves.otherVersionText", { save: versionOf(t, otherSave.save.code ?? ""), game: versionOf(t, otherSave.edition) })}>
          <DontAsk on={dontAsk} onChange={setDontAsk} />
        </Confirm>
      </>}
      {reprepareFor && <>
        <div className="veil" onClick={() => setReprepareFor(null)} />
        <Confirm safe title={t("prep.reprepareTitle")} ok={t("prep.repreparePick")}
          text={t("prep.reprepareWarning", { game: versionLabel(reprepareFor), code: reprepareFor.id })}
          onOk={chooseReprepare} onCancel={() => setReprepareFor(null)} />
      </>}
      {failedStart && <>
        <div className="veil" onClick={() => setFailedStart(null)} />
        <Confirm safe title={t("failedStart.title")} text={failedStart.failures > 1 ? t("failedStart.again", { count: failedStart.failures }) : t("failedStart.first")}
          ok={failedStart.previous ? t("failedStart.goBack", { previous: failedStart.previous }) : undefined}
          onOk={() => goBack(failedStart.gameCode)} onCancel={() => setFailedStart(null)} cancel={t("app.close")}>
          {failedStart.mods && <p>{t("failedStart.mods")}</p>}
          {failedStart.previous && <p>{t("failedStart.canGoBack", { version: failedStart.version, previous: failedStart.previous })}</p>}
          <p className="hint"><Sk size="sm" icon="bug" onClick={() => makeReport(failedStart.gameCode)}>{t("failedStart.report")}</Sk></p>
          <p className="hint">{t("failedStart.reportHint")}</p>
        </Confirm>
      </>}
      {showDamaged && <>
        <div className="veil" onClick={closeDamaged} />
        <Confirm safe title={t("damagedCopy.title")} text={t("damagedCopy.modified")} onOk={closeDamaged} onCancel={closeDamaged} cancel={t("app.close")}>
          <p>{t("damagedCopy.again")}</p>
        </Confirm>
      </>}
      {confirmNew && <>
        <div className="veil" onClick={() => setConfirmNew(null)} />
        <Confirm title={t("home.newFileTitle")} ok={t("home.newFileOk")} onOk={newGame} onCancel={() => setConfirmNew(null)}
          text={t("home.newFileText", { count: saves?.length ?? 0 })} />
      </>}
      {saved.dialogs}
      {mods.dialogs}
      {report && <>
        {!logs && <div className="veil" onClick={() => setReport(null)} />}
        <BugReport hidden={!!logs} game={game} games={games} log={report.log} draft={report.draft} onNote={setNote} onClose={() => setReport(null)} onLogs={(start) => setLogs({ start })} />
      </>}
      {logs && <>
        <div className="veil" onClick={() => setLogs(null)} />
        <Logs games={games} start={logs.start} onNote={setNote} onClose={() => setLogs(null)}
          onAttach={(l) => { setLogs(null); setReport((r) => ({ ...r, log: l })); setNote({ text: t("logs.attached") }); }} />
      </>}
      {!android && <PadDialogs />}
      {note && <Toast note={note} onDone={() => setNote(null)} />}
      {news && <News status={upd.status} checking={upd.checking} running={upd.running} error={upd.error}
        onUpdate={updateAll} onCheck={() => upd.refresh(true)} onClose={() => { setNews(false); upd.setError(null); }} />}
      {confirmOnlineClose && <>
        <div className="veil" onClick={() => setConfirmOnlineClose(false)} />
        <Confirm safe title={t("online.play.closeTitle")} text={t("online.play.closeText")}
          ok={t("online.play.closeAnyway")} cancel={t("online.play.stayOpen")}
          onOk={() => { setConfirmOnlineClose(false); void onlineCloseApproved().catch(fail); }}
          onCancel={() => setConfirmOnlineClose(false)} />
      </>}
    </div>
  );
}
