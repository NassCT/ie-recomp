import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { TitleBar } from "./components/TitleBar";
import { Nav, pages, type PageId } from "./components/Nav";
import { Footer, type Hint } from "./components/Footer";
import { GameMenu, LangMenu, SaveMenu } from "./components/Menus";
import { News } from "./components/News";
import { Act, Empty, Sk } from "./components/ui";
import { Accueil } from "./pages/Accueil";
import { Sauvegardes } from "./pages/Sauvegardes";
import { Mods } from "./pages/Mods";
import { Succes } from "./pages/Succes";
import { Galerie } from "./pages/Galerie";
import { Parametres } from "./pages/Parametres";
import { games } from "./data/mock";
import { useUpdates } from "./lib/updates";
import { currentSave, importInstall, readiness, type Readiness, deleteSave, duplicateSave, exportSave, renameSave, listBackups, restoreBackup, type Backup, importSave, loadMods, loadSaves, loadShots, play as startGame, setModEnabled } from "./data/source";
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
  accueil: [["A", "aide.jouer"], ["B", "aide.retour"], ["LR", "aide.onglets"], ["K", "aide.rechercher"]],
  sauvegardes: [["A", "aide.jouer"], ["UD", "aide.choisir"], ["X", "aide.dupliquer"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  mods: [["A", "aide.activer"], ["UD", "aide.choisir"], ["Y", "aide.options"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  succes: [["UD", "aide.parcourir"], ["X", "aide.filtrer"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  galerie: [["A", "aide.agrandir"], ["X", "aide.copier"], ["Y", "aide.supprimer"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  parametres: [["UD", "aide.choisir"], ["A", "aide.modifier"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
};

/** Lit l'état initial dans l'adresse (#page/menu), pratique pour les captures et le développement. */
function fromHash(): { page: PageId; menu: Menu; news: boolean } {
  const [p, m] = location.hash.slice(1).split("/");
  const page = (pages.some(([id]) => id === p) ? p : "accueil") as PageId;
  return { page, menu: (["save", "lang", "game"].includes(m) ? m : null) as Menu, news: m === "news" };
}

/** Aucune sauvegarde : commencer une partie, ou en importer une. */
function NoSave({ running, error, onNew, onImport }: { running: boolean; error: string | null; onNew: () => void; onImport: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="page nosave">
      <Act label={t(running ? "accueil.enJeu" : "accueil.nouvelle")} busy={running} onClick={onNew} />
      {error && <div className="play-error">{error}</div>}
      <Empty icon="save" title={t("vide.sauvegardesTitre")} text={t("vide.sauvegardes")}
        action={<Sk size="sm" icon="import" onClick={onImport}>{t("sauvegardes.importer")}</Sk>} />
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
  useEffect(() => { if (page === "galerie") loadShots().then(setShots).catch((e) => console.error("Lecture des captures impossible", e)); }, [page]);
  useEffect(() => { if (page === "mods") loadMods().then(setMods).catch((e) => console.error("Lecture des mods impossible", e)); }, [page]);
  const toggleMod = (id: string, on: boolean) => {
    setMods((list) => list.map((m) => (m.id === id ? { ...m, enabled: on } : m)));
    setModEnabled(id, on).catch((e) => { console.error("Changement du mod impossible", e); loadMods().then(setMods); });
  };
  // Gérer les sauvegardes : chaque action relit la liste, choisit la nouvelle sauvegarde, et dit ce qui s'est passé.
  const [note, setNote] = useState<Note | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<Save | null>(null);
  const [renaming, setRenaming] = useState<Save | null>(null);
  const [backups, setBackups] = useState<{ save: Save; list: Backup[] | null } | null>(null);
  const [restoring, setRestoring] = useState<Backup | null>(null);
  const fail = (e: unknown) => setNote({ text: String(e).replace(/^Error: /, ""), error: true });
  const reload = (pick?: string) => loadSaves().then((list) => { setSaves(list); if (pick) setSaveId(pick); });
  const saveActions = {
    onImport: () => { setMenu(null); importSave().then((id) => { if (id) return reload(id).then(() => setNote({ text: t("sauvegardes.importee") })); }).catch(fail); },
    onDuplicate: (id: string) => duplicateSave(id).then((nid) => reload(nid).then(() => setNote({ text: t("sauvegardes.dupliquee") }))).catch(fail),
    onRename: (id: string) => setRenaming(saves?.find((s) => s.id === id) ?? null),
    onBackups: (id: string) => {
      const save = saves?.find((s) => s.id === id);
      if (!save) return;
      setBackups({ save, list: null });
      listBackups(id).then((list) => setBackups({ save, list })).catch(fail);
    },
    onExport: (id: string) => exportSave(id).then((done) => { if (done) setNote({ text: t("sauvegardes.exportee") }); }).catch(fail),
    onDelete: (id: string) => setConfirmDelete(saves?.find((s) => s.id === id) ?? null),
  };
  const doDelete = (s: Save) => {
    setConfirmDelete(null);
    deleteSave(s.id).then(() => reload().then(() => { setSaveId(""); setNote({ text: t("sauvegardes.supprimee") }); })).catch(fail);
  };
  // Le jeu est-il prêt ? Sinon l'accueil montre le premier lancement ou la préparation.
  const [ready, setReady] = useState<Readiness | null>(null);
  useEffect(() => { readiness().then(setReady).catch((e) => { console.error("État du jeu illisible", e); setReady("ready"); }); }, []);
  const prepping = ready !== null && ready !== "ready";
  const onReady = useCallback(() => { setReady("ready"); setNote({ text: t("prep.pret") }); }, [t]);
  const onRefresh = useCallback(() => { readiness().then(setReady).catch(() => {}); }, []);
  // Les mises à jour : le kit téléchargé fait refaire le jeu (l'accueil montre la préparation).
  const upd = useUpdates();
  const updateAll = () => upd.runAll(() => { onRefresh(); upd.refresh(); });
  const kitSetup = {
    token: !!upd.status?.token, running: upd.running, error: upd.error, onToken: upd.saveToken,
    onDownload: () => { upd.run("kit").then((ok) => { if (ok) { onRefresh(); upd.refresh(); } }); },
  };
  const onImportInstall = () => importInstall().then((r) => {
    if (!r) return;
    setNote({ text: t("parametres.reprendre.fait", { saves: r.saves, mods: r.mods, captures: r.shots }) });
    return reload();
  }).catch(fail);

  const [running, setRunning] = useState(false);
  const [playError, setPlayError] = useState<string | null>(null);
  const play = () => {
    if (prepping) { setPage("accueil"); return; }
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
      if (e.key === "Escape") { setMenu(null); setNews(false); setConfirmDelete(null); setRenaming(null); setRestoring(null); setBackups(null); }
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      const i = pages.findIndex(([id]) => id === page);
      if (e.key === "q" || e.key === "e") setPage(pages[(i + (e.key === "e" ? 1 : pages.length - 1)) % pages.length][0]);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [page]);

  const home = page === "accueil";
  return (
    <div className="app">
      <Art id="a05" className={`backdrop${home ? "" : " banner"}`} />
      <div className={`speed${home ? "" : " banner"}`} />
      <TitleBar game={game} langName={langs.find((l) => l.code === i18n.language)?.name ?? i18n.language} menu={menu}
        hasUpdate={!!upd.available} music={music} onMenu={toggleMenu} onUpdate={() => setNews(true)} onMusic={() => setMusic(!music)} />
      <Nav page={page} onPage={(p) => { setPage(p); setMenu(null); }} />

      {home && prepping && <Preparation state={ready!} returning={!!saves?.length} onReady={onReady} onRefresh={onRefresh} onImportInstall={onImportInstall} kit={kitSetup} />}
      {save ? (<>
        {home && !prepping && <Accueil save={save} count={saves!.length} running={running} error={playError} menuOpen={menu === "save"} onChange={() => toggleMenu("save")} onPlay={play} onImport={saveActions.onImport} />}
        {page === "sauvegardes" && <Sauvegardes saves={saves!} current={save.id} running={running} onPick={setSaveId} onPlay={play} actions={saveActions} />}
        {page === "succes" && <Succes list={achievementsFor(save)} save={save} />}
      </>) : saves && !(home && prepping) && ["accueil", "sauvegardes", "succes"].includes(page) &&
        <NoSave running={running} error={playError} onNew={play} onImport={saveActions.onImport} />}
      {page === "galerie" && <Galerie key={shots.map((s) => s.id).join()} shots={shots} />}
      {page === "mods" && <Mods mods={mods} onToggle={toggleMod} />}
      {page === "parametres" && <Parametres onNote={setNote} onNews={() => setNews(true)} />}

      <Footer hints={hints[page]} update={upd.available ?? undefined} onNews={() => setNews(true)} />

      {(menu || news) && <div className="veil" onClick={() => { setMenu(null); setNews(false); }} />}
      {menu === "save" && saves && save && <SaveMenu saves={saves} current={save.id} onPick={(id) => { setSaveId(id); setMenu(null); }} onManage={() => { setPage("sauvegardes"); setMenu(null); }} onImport={saveActions.onImport} />}
      {menu === "lang" && <LangMenu langs={langs} current={i18n.language} onPick={(c) => { setLanguage(c); setMenu(null); }} />}
      {menu === "game" && <GameMenu games={games} current={gameId} onPick={(id) => { setGameId(id); setMenu(null); }} />}
      {confirmDelete && <>
        <div className="veil" onClick={() => setConfirmDelete(null)} />
        <Confirm danger title={t("sauvegardes.supprimerTitre")} ok={t("sauvegardes.supprimer")} onOk={() => doDelete(confirmDelete)} onCancel={() => setConfirmDelete(null)}
          text={t("sauvegardes.supprimerTexte", { nom: saveName(t, confirmDelete) })} />
      </>}
      {renaming && <>
        <div className="veil" onClick={() => setRenaming(null)} />
        <Prompt title={t("sauvegardes.renommerTitre")} text={t("sauvegardes.renommerTexte")} value={renaming.name ?? ""}
          placeholder={saveName(t, { ...renaming, name: undefined, copy: undefined })} onCancel={() => setRenaming(null)}
          onOk={(v) => { const id = renaming.id; setRenaming(null); renameSave(id, v).then(() => reload(id)).then(() => setNote({ text: t("sauvegardes.renommee") })).catch(fail); }} />
      </>}
      {backups && !restoring && <>
        <div className="veil" onClick={() => setBackups(null)} />
        <Backups title={t("copies.titreDe", { nom: saveName(t, backups.save) })} list={backups.list} onRestore={setRestoring} onClose={() => setBackups(null)} />
      </>}
      {restoring && <>
        <div className="veil" onClick={() => setRestoring(null)} />
        <Confirm title={t("copies.remettreTitre")} ok={t("copies.remettre")} onCancel={() => setRestoring(null)}
          text={t("copies.remettreTexte", { nom: backups ? saveName(t, backups.save) : "" })}
          onOk={() => { const b = restoring; setRestoring(null); setBackups(null);
            restoreBackup(b.id).then((id) => reload(id)).then(() => setNote({ text: t("copies.remise") })).catch(fail); }} />
      </>}
      {note && <Toast note={note} onDone={() => setNote(null)} />}
      {news && <News status={upd.status} checking={upd.checking} running={upd.running} error={upd.error}
        onUpdate={updateAll} onCheck={() => upd.refresh()} onToken={upd.saveToken} onClose={() => { setNews(false); upd.setError(null); }} />}
    </div>
  );
}
