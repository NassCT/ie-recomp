import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { TitleBar } from "./components/TitleBar";
import { Nav, pages, type PageId } from "./components/Nav";
import { Footer, type Hint } from "./components/Footer";
import { GameMenu, LangMenu, SaveMenu } from "./components/Menus";
import { News } from "./components/News";
import { Act, Empty, Sk } from "./components/ui";
import { Home } from "./pages/Home";
import { Saves } from "./pages/Saves";
import { Mods } from "./pages/Mods";
import { Achievements } from "./pages/Achievements";
import { Gallery } from "./pages/Gallery";
import { Settings } from "./pages/Settings";
import { games } from "./data/mock";
import { useUpdates } from "./lib/updates";
import { currentSave, importInstall, readiness, type Readiness, deleteSave, duplicateSave, exportSave, renameSave, listBackups, restoreBackup, type Backup, importSave, installMod, uninstallMod, loadMods, loadSaves, loadShots, play as startGame, setModEnabled } from "./data/source";
import { Backups, Confirm, Prompt, Toast, type Note } from "./components/Dialogs";
import { Preparation } from "./components/Preparation";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./lib/backend";
import { achievementsFor } from "./data/achievements";
import type { Mod, Save, Shot } from "./data/types";
import { Art } from "./lib/art";
import { saveName } from "./lib/format";
import { languages, setLanguage } from "./i18n";

type Menu = "save" | "lang" | "game" | null;

const hints: Record<PageId, [Hint, string][]> = {
  home: [["A", "hints.play"], ["B", "hints.back"], ["LR", "hints.tabs"], ["K", "hints.search"]],
  saves: [["A", "hints.play"], ["UD", "hints.select"], ["X", "hints.duplicate"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  mods: [["A", "hints.toggle"], ["UD", "hints.select"], ["Y", "hints.options"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  achievements: [["UD", "hints.browse"], ["X", "hints.filter"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  gallery: [["A", "hints.enlarge"], ["X", "hints.copy"], ["Y", "hints.delete"], ["B", "hints.back"], ["LR", "hints.tabs"]],
  settings: [["UD", "hints.select"], ["A", "hints.edit"], ["B", "hints.back"], ["LR", "hints.tabs"]],
};

/** Lit l'état initial dans l'adresse (#page/menu), pratique pour les captures et le développement. */
function fromHash(): { page: PageId; menu: Menu; news: boolean } {
  const [p, m] = location.hash.slice(1).split("/");
  const page = (pages.some(([id]) => id === p) ? p : "home") as PageId;
  return { page, menu: (["save", "lang", "game"].includes(m) ? m : null) as Menu, news: m === "news" };
}

/** Aucune sauvegarde : commencer une partie, ou en importer une. */
function NoSave({ running, error, onNew, onImport }: { running: boolean; error: string | null; onNew: () => void; onImport: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="page nosave">
      <Act label={t(running ? "home.playing" : "home.newGame")} busy={running} onClick={onNew} />
      {error && <div className="play-error">{error}</div>}
      <Empty icon="save" title={t("empty.savesTitle")} text={t("empty.saves")}
        action={<Sk size="sm" icon="import" onClick={onImport}>{t("saves.import")}</Sk>} />
    </div>
  );
}

export default function App() {
  const { t, i18n } = useTranslation();
  const init = useMemo(fromHash, []);
  const [page, setPage] = useState<PageId>(init.page);
  const [menu, setMenu] = useState<Menu>(init.menu);
  const [news, setNews] = useState(init.news);
  const [saves, setSaves] = useState<Save[] | null>(null);
  const [saveId, setSaveId] = useState("");
  const [gameId, setGameId] = useState(games[0].id);
  const [music, setMusic] = useState(true);
  // Les mods, relus chaque fois qu'on ouvre la page (on a pu en déposer un dans le dossier).
  const [mods, setMods] = useState<Mod[]>([]);
  const langs = useMemo(languages, []);

  // Les sauvegardes du dossier du jeu (côté Rust) ; la plus récente est choisie au départ.
  useEffect(() => {
    // La sauvegarde de ie2.ini (celle du jeu) si elle est dans la liste, sinon la plus récente.
    Promise.all([loadSaves(), currentSave()]).then(([list, cur]) => {
      setSaves(list);
      setSaveId((id) => id || (list.some((s) => s.id === cur) ? cur! : list[0]?.id ?? ""));
    })
      .catch((e) => { console.error("Lecture des sauvegardes impossible", e); setSaves([]); });
  }, []);
  const save = saves?.find((s) => s.id === saveId) ?? saves?.[0];
  const game = games.find((g) => g.id === gameId)!;
  const toggleMenu = (m: Exclude<Menu, null>) => setMenu((cur) => (cur === m ? null : m));
  // Les captures, relues chaque fois qu'on ouvre la Galerie (le jeu a pu en faire).
  const [shots, setShots] = useState<Shot[]>([]);
  useEffect(() => { if (page === "gallery") loadShots().then(setShots).catch((e) => console.error("Lecture des captures impossible", e)); }, [page]);
  useEffect(() => { if (page === "mods") loadMods().then(setMods).catch((e) => console.error("Lecture des mods impossible", e)); }, [page]);
  const toggleMod = (id: string, on: boolean) => {
    setMods((list) => list.map((m) => (m.id === id ? { ...m, enabled: on } : m)));
    setModEnabled(id, on).catch((e) => { console.error("Changement du mod impossible", e); loadMods().then(setMods); });
  };
  // Gérer les sauvegardes : chaque action relit la liste, choisit la nouvelle sauvegarde, et dit ce qui s'est passé.
  const [note, setNote] = useState<Note | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<Save | null>(null);
  const [uninstalling, setUninstalling] = useState<Mod | null>(null);
  const [renaming, setRenaming] = useState<Save | null>(null);
  const [backups, setBackups] = useState<{ save: Save; list: Backup[] | null } | null>(null);
  const [restoring, setRestoring] = useState<Backup | null>(null);
  const fail = (e: unknown) => setNote({ text: String(e).replace(/^Error: /, ""), error: true });
  const reload = (pick?: string) => loadSaves().then((list) => { setSaves(list); if (pick) setSaveId(pick); });
  const saveActions = {
    onImport: () => { setMenu(null); importSave().then((id) => { if (id) return reload(id).then(() => setNote({ text: t("saves.imported") })); }).catch(fail); },
    onDuplicate: (id: string) => duplicateSave(id).then((nid) => reload(nid).then(() => setNote({ text: t("saves.duplicated") }))).catch(fail),
    onRename: (id: string) => setRenaming(saves?.find((s) => s.id === id) ?? null),
    onBackups: (id: string) => {
      const save = saves?.find((s) => s.id === id);
      if (!save) return;
      setBackups({ save, list: null });
      listBackups(id).then((list) => setBackups({ save, list })).catch(fail);
    },
    onExport: (id: string) => exportSave(id).then((done) => { if (done) setNote({ text: t("saves.exported") }); }).catch(fail),
    onDelete: (id: string) => setConfirmDelete(saves?.find((s) => s.id === id) ?? null),
  };
  const reloadMods = () => loadMods().then(setMods);
  const onInstallMod = useCallback((path?: string) => {
    installMod(path).then((r) => {
      if (!r) return;
      return loadMods().then(setMods).then(() => setNote({ text: t(r.replaced ? "mods.replacedDone" : "mods.installDone", { name: r.name }) }));
    }).catch((e) => setNote({ text: String(e).replace(/^Error: /, ""), error: true }));
  }, [t]);
  const doUninstall = (m: Mod) => {
    setUninstalling(null);
    uninstallMod(m.id).then(reloadMods).then(() => setNote({ text: t("mods.uninstalled", { name: m.name }) })).catch(fail);
  };
  const doDelete = (s: Save) => {
    setConfirmDelete(null);
    deleteSave(s.id).then(() => reload().then(() => { setSaveId(""); setNote({ text: t("saves.deleted") }); })).catch(fail);
  };
  // Le jeu est-il prêt ? Sinon l'accueil montre le premier lancement ou la préparation.
  const [ready, setReady] = useState<Readiness | null>(null);
  useEffect(() => { readiness().then(setReady).catch((e) => { console.error("État du jeu illisible", e); setReady("ready"); }); }, []);
  const prepping = ready !== null && ready !== "ready";
  const onReady = useCallback(() => { setReady("ready"); setNote({ text: t("prep.ready") }); }, [t]);
  const onRefresh = useCallback(() => { readiness().then(setReady).catch(() => {}); }, []);
  // Les mises à jour : le kit téléchargé fait refaire le jeu (l'accueil montre la préparation).
  const upd = useUpdates();
  const updateAll = () => upd.runAll(() => { onRefresh(); upd.refresh(); });
  const kitSetup = {
    running: upd.running, error: upd.error,
    onDownload: () => { upd.run("kit").then((ok) => { if (ok) { onRefresh(); upd.refresh(); } }); },
  };
  const onImportInstall = () => importInstall().then((r) => {
    if (!r) return;
    setNote({ text: t("settings.importInstall.done", { saves: r.saves, mods: r.mods, shots: r.shots }) });
    return reload();
  }).catch(fail);

  const [running, setRunning] = useState(false);
  const [playError, setPlayError] = useState<string | null>(null);
  const play = () => {
    if (prepping) { setPage("home"); return; }
    if (running) return;
    setPlayError(null);
    startGame(save?.id).then(() => setRunning(inTauri)).catch((e) => setPlayError(String(e)));
  };
  // Le jeu fermé : le bouton revient, et les sauvegardes sont relues (le jeu vient d'écrire).
  useEffect(() => {
    if (!inTauri) return;
    // Après une nouvelle partie, la sauvegarde qu'elle a créée est choisie.
    const off = listen("game-exited", () => {
      setRunning(false);
      Promise.all([loadSaves(), currentSave()]).then(([list, cur]) => {
        setSaves(list);
        setSaveId((id) => (list.some((s) => s.id === id) ? id : list.some((s) => s.id === cur) ? cur! : list[0]?.id ?? ""));
      });
    });
    return () => { off.then((f) => f()); };
  }, []);

  // Clavier : Échap ferme, LB/RB (ou Q/E) changent d'onglet.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { setMenu(null); setNews(false); setConfirmDelete(null); setUninstalling(null); setRenaming(null); setRestoring(null); setBackups(null); }
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      const i = pages.findIndex(([id]) => id === page);
      if (e.key === "q" || e.key === "e") setPage(pages[(i + (e.key === "e" ? 1 : pages.length - 1)) % pages.length][0]);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [page]);

  const home = page === "home";
  return (
    <div className="app">
      <Art id="a05" className={`backdrop${home ? "" : " banner"}`} />
      <div className={`speed${home ? "" : " banner"}`} />
      <TitleBar game={game} langName={langs.find((l) => l.code === i18n.language)?.name ?? i18n.language} menu={menu}
        hasUpdate={!!upd.available} music={music} onMenu={toggleMenu} onUpdate={() => setNews(true)} onMusic={() => setMusic(!music)} />
      <Nav page={page} onPage={(p) => { setPage(p); setMenu(null); }} />

      {prepping && <Preparation visible={home} state={ready!} returning={!!saves?.length} onReady={onReady} onRefresh={onRefresh} onImportInstall={onImportInstall} kit={kitSetup} />}
      {save ? (<>
        {home && !prepping && <Home save={save} count={saves!.length} running={running} error={playError} menuOpen={menu === "save"} onChange={() => toggleMenu("save")} onPlay={play} onImport={saveActions.onImport} />}
        {page === "saves" && <Saves saves={saves!} current={save.id} running={running} onPick={setSaveId} onPlay={play} actions={saveActions} />}
        {page === "achievements" && <Achievements list={achievementsFor(save)} save={save} />}
      </>) : saves && !(home && prepping) && ["home", "saves", "achievements"].includes(page) &&
        <NoSave running={running} error={playError} onNew={play} onImport={saveActions.onImport} />}
      {page === "gallery" && <Gallery key={shots.map((s) => s.id).join()} shots={shots} />}
      {page === "mods" && <Mods mods={mods} onToggle={toggleMod} onInstall={onInstallMod} onUninstall={setUninstalling} />}
      {page === "settings" && <Settings onNote={setNote} onNews={() => setNews(true)} />}

      <Footer hints={hints[page]} update={upd.available ?? undefined} onNews={() => setNews(true)} />

      {(menu || news) && <div className="veil" onClick={() => { setMenu(null); setNews(false); }} />}
      {menu === "save" && saves && save && <SaveMenu saves={saves} current={save.id} onPick={(id) => { setSaveId(id); setMenu(null); }} onManage={() => { setPage("saves"); setMenu(null); }} onImport={saveActions.onImport} />}
      {menu === "lang" && <LangMenu langs={langs} current={i18n.language} onPick={(c) => { setLanguage(c); setMenu(null); }} />}
      {menu === "game" && <GameMenu games={games} current={gameId} onPick={(id) => { setGameId(id); setMenu(null); }} />}
      {confirmDelete && <>
        <div className="veil" onClick={() => setConfirmDelete(null)} />
        <Confirm danger title={t("saves.deleteTitle")} ok={t("saves.delete")} onOk={() => doDelete(confirmDelete)} onCancel={() => setConfirmDelete(null)}
          text={t("saves.deleteText", { name: saveName(t, confirmDelete) })} />
      </>}
      {uninstalling && <>
        <div className="veil" onClick={() => setUninstalling(null)} />
        <Confirm danger title={t("mods.uninstallTitle")} ok={t("mods.uninstall")} onOk={() => doUninstall(uninstalling)} onCancel={() => setUninstalling(null)}
          text={t("mods.uninstallText", { name: uninstalling.name })} />
      </>}
      {renaming && <>
        <div className="veil" onClick={() => setRenaming(null)} />
        <Prompt title={t("saves.renameTitle")} text={t("saves.renameText")} value={renaming.name ?? ""}
          placeholder={saveName(t, { ...renaming, name: undefined, copy: undefined })} onCancel={() => setRenaming(null)}
          onOk={(v) => { const id = renaming.id; setRenaming(null); renameSave(id, v).then(() => reload(id)).then(() => setNote({ text: t("saves.renamed") })).catch(fail); }} />
      </>}
      {backups && !restoring && <>
        <div className="veil" onClick={() => setBackups(null)} />
        <Backups title={t("backups.titleOf", { name: saveName(t, backups.save) })} list={backups.list} onRestore={setRestoring} onClose={() => setBackups(null)} />
      </>}
      {restoring && <>
        <div className="veil" onClick={() => setRestoring(null)} />
        <Confirm title={t("backups.restoreTitle")} ok={t("backups.restore")} onCancel={() => setRestoring(null)}
          text={t("backups.restoreText", { name: backups ? saveName(t, backups.save) : "" })}
          onOk={() => { const b = restoring; setRestoring(null); setBackups(null);
            restoreBackup(b.id).then((id) => reload(id)).then(() => setNote({ text: t("backups.restored") })).catch(fail); }} />
      </>}
      {note && <Toast note={note} onDone={() => setNote(null)} />}
      {news && <News status={upd.status} checking={upd.checking} running={upd.running} error={upd.error}
        onUpdate={updateAll} onCheck={() => upd.refresh()} onClose={() => { setNews(false); upd.setError(null); }} />}
    </div>
  );
}
