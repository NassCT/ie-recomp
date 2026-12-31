// The saves of the version played: the list and the one chosen, what the Saves page does with them,
// the deleted ones and the quick saves. The dialogs come with them (App.tsx draws `dialogs`).
import { useCallback, useEffect, useRef, useState } from "react";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { Backups, Confirm, Prompt, type Note } from "../components/Dialogs";
import { DeletedSaves, QuickSaves, SharedTeams } from "../components/SaveFiles";
import { DontAsk } from "./DontAsk";
import { addSharedTeam, currentGame, currentSave, deleteSave, deleteState, duplicateSave, exportSave, exportSharedTeam, importSaveFrom, launcherSettings, listBackups, loadDamagedSaves, loadDeletedSaves, loadSaves, loadSharedTeams, loadStates, pickSaveFile, removeSharedTeam, renameSave, repairSave, restoreBackup, restoreSave, setLauncherSettings, type Backup, type QuickSave, type SharedTeam } from "../data/source";
import type { Game, Save } from "../data/types";
import { is3ds } from "../lib/cartridges";
import { errorCode, errorParams, errorText } from "../lib/errors";
import { isOtherVersion, saveName, versionText } from "../lib/format";

/** "Tempête de Feu — FR (BEEF)": the version a save was made with, in a question. */
export function versionOf(t: TFunction, code: string): string {
const v = versionText(t, code); return `${[v.game, v.region].filter(Boolean).join(" — ")} (${code})`;
}

/** The save shown when none was chosen: the one in the version's settings file if listed, otherwise
 *  the most recent of the version's own cartridge, otherwise the most recent. */
function firstSave(list: Save[], cur: string | null | undefined): string {
  if (cur && list.some((s) => s.id === cur)) return cur;
  const id = currentGame()?.id;
  return (list.find((s) => !id || !isOtherVersion(s, id)) ?? list[0])?.id ?? "";
}

/** `page`: the page open when it is Home or Saves, else null (the deleted saves and the quick saves
 *  are read again each time one of them opens). */
export function useSaves({ page, game, setNote }: { page: string | null; game: Game; setNote: (n: Note) => void }) {
  const { t } = useTranslation();
  const ctr = is3ds(game);
  const edition = game.id;
  const editionRef = useRef(edition);
  editionRef.current = edition;
  const sameEdition = () => editionRef.current === edition;
  // Where an IE3 save set aside is kept (saves.rs `remove_3ds`, the 3DS engine's own place).
  const setAside3ds = (id: string) => `saves/${id}/save-backups/`;
  const [saveList, setSaveList] = useState<{ edition: string; list: Save[] } | null>(null);
  const saves = saveList?.edition === edition ? saveList.list : null;
  const [saveId, setSaveId] = useState("");
  const save = saves?.find((s) => s.id === saveId) ?? saves?.[0];
  const [confirmDelete, setConfirmDelete] = useState<Save | null>(null);
  const [renaming, setRenaming] = useState<Save | null>(null);
  const [backups, setBackups] = useState<{ save: Save; list: Backup[] | null } | null>(null);
  const [restoring, setRestoring] = useState<Backup | null>(null);
  const [teams, setTeams] = useState<{ save: Save; list: SharedTeam[] | null } | null>(null);
  const fail = (e: unknown) => setNote({ text: errorText(e, t), error: true });
  // The deleted saves and the quick saves, read when the Saves page opens and after each change.
  const [files, setFiles] = useState<"deleted" | "states" | null>(null);
  const [deletedSaves, setDeletedSaves] = useState<Save[] | null>(null);
  const [states, setStates] = useState<QuickSave[] | null>(null);
  const [damaged, setDamaged] = useState<string[]>([]);
  const filesRead = useRef(0);
  const reloadFiles = useCallback(() => {
    // Only the latest read: another game's files never replace those of the game shown.
    const mine = ++filesRead.current;
    const code = editionRef.current;
    loadDeletedSaves(code).then((list) => { if (mine === filesRead.current && code === editionRef.current) setDeletedSaves(list); })
      .catch((e) => { console.error("Could not read the deleted saves", e); if (mine === filesRead.current && code === editionRef.current) setDeletedSaves([]); });
    loadDamagedSaves(code).then((list) => { if (mine === filesRead.current && code === editionRef.current) setDamaged(list); })
      .catch((e) => { console.error("Could not look for damaged saves", e); if (mine === filesRead.current && code === editionRef.current) setDamaged([]); });
    loadStates(code).then((list) => { if (mine === filesRead.current && code === editionRef.current) setStates(list); })
      .catch((e) => { console.error("Could not read the quick saves", e); if (mine === filesRead.current && code === editionRef.current) setStates([]); });
  }, []);
  useEffect(() => {
    filesRead.current++;
    setStates(null);
    setDamaged([]);
    setDeletedSaves(null);
  }, [game.id]);
  useEffect(() => { if (page) reloadFiles(); }, [page, game.id, reloadFiles]);
  const reads = useRef(0);
  const reload = (pick?: string) => {
    if (!sameEdition()) return Promise.resolve();
    const mine = ++reads.current;
    return loadSaves(edition).then((list) => {
      if (!sameEdition() || mine !== reads.current) return;
      setSaveList({ edition, list });
      if (pick) setSaveId(pick);
    });
  };
  // The save editor changed a save; refresh only the edition shown.
  useEffect(() => {
    const f = () => { void reload().catch(fail); };
    window.addEventListener("ie-saves-changed", f);
    return () => window.removeEventListener("ie-saves-changed", f);
  }, [edition]); // eslint-disable-line react-hooks/exhaustive-deps
  // A save of another version (Ventisca Eterna while Tempête de Feu is played) asks first, on import
  // as on play, unless the player ticked « Don't show this message again » (Settings › Advanced
  // turns it back on). The Rust side checks the same setting.
  const [warnOther, setWarnOther] = useState(true);
  const [dontAsk, setDontAsk] = useState(false);
  useEffect(() => {
    launcherSettings().then((c) => setWarnOther(c.warnOtherVersion !== false)).catch(() => {});
    const f = (e: Event) => setWarnOther((e as CustomEvent<{ warnOtherVersion?: boolean }>).detail?.warnOtherVersion !== false);
    window.addEventListener("launcher-settings", f);
    return () => window.removeEventListener("launcher-settings", f);
  }, []);
  const stopAsking = () => { setWarnOther(false); launcherSettings().then((c) => setLauncherSettings({ ...c, warnOtherVersion: false })).catch(fail); };
  const [otherImport, setOtherImport] = useState<{ path: string; code: string; edition: string } | null>(null);
  const importFrom = (path: string, expectedCode: string, force = false) => {
    importSaveFrom(path, force || !warnOther, expectedCode)
      .then(async (id) => {
        await reload(id);
        setNote({ text: t("saves.imported") });
        reloadFiles();
      })
      .catch((e) => { if (errorCode(e) === "saves.otherVersion") { setDontAsk(false); if (sameEdition()) setOtherImport({ path, code: errorParams(e).code ?? "", edition: expectedCode }); } else fail(e); });
  };
  // Only where the dialog still shows this save: it may have been closed, or opened on another one.
  const showTeams = (save: Save, list: SharedTeam[]) => sameEdition() && setTeams((x) => (x?.save.id === save.id ? { save, list } : x));
  // One action at a time: each one reads the save, then writes it.
  const [teamsBusy, setTeamsBusy] = useState(false);
  const onTeamsOf = (work: Promise<unknown>) => { setTeamsBusy(true); work.catch(fail).finally(() => setTeamsBusy(false)); };
  const saveActions = {
    onImport: () => { pickSaveFile(game.platform).then((path) => { if (path) importFrom(path, edition); }).catch(fail); },
    onDuplicate: (id: string) => duplicateSave(id, edition).then((nid) => reload(nid).then(() => setNote({ text: t("saves.duplicated") }))).catch(fail),
    onRename: (id: string) => setRenaming(saves?.find((s) => s.id === id) ?? null),
    onBackups: (id: string) => {
      const save = saves?.find((s) => s.id === id);
      if (!save) return;
      setBackups({ save, list: null });
      listBackups(id, edition).then((list) => { if (sameEdition()) setBackups(x => x?.save.id === id ? { save, list } : x); }).catch((e) => { setBackups(null); fail(e); });
    },
    onTeams: (id: string) => {
      const save = saves?.find((s) => s.id === id);
      if (!save) return;
      setTeams({ save, list: null });
      loadSharedTeams(id, edition).then((list) => showTeams(save, list)).catch((e) => { setTeams((x) => (x?.save.id === id ? null : x)); fail(e); });
    },
    onExport: (id: string) => exportSave(id, saves?.find((x) => x.id === id)?.code, edition).then((done) => { if (done) setNote({ text: t("saves.exported") }); }).catch(fail),
    onDelete: (id: string) => setConfirmDelete(saves?.find((s) => s.id === id) ?? null),
  };
  const doDelete = (s: Save) => {
    setConfirmDelete(null);
    deleteSave(s.id, edition).then(() => reload().then(() => { setSaveId(""); setNote({ text: t("saves.deleted") }); reloadFiles(); })).catch(fail);
  };
  // The teams changed: read again, with the save's mark (« Modified »).
  const teamsChanged = (save: Save, text: string) => loadSharedTeams(save.id, edition).then((list) => { showTeams(save, list); setNote({ text }); return reload(); });
  const doRestore = (s: Save) => {
    restoreSave(s.id, edition).then((id) => reload(id)).then(() => { setNote({ text: t("saves.restored", { name: saveName(t, s) }) }); reloadFiles(); }).catch(fail);
  };
  // Said once, wherever the player is: the list alone would only look shorter.
  const told = useRef(false);
  useEffect(() => {
    if (told.current || !damaged.length || page !== "home") return;
    told.current = true;
    setNote({ text: t("saves.damaged.note", { count: damaged.length }), error: true });
  }, [damaged, page]); // eslint-disable-line react-hooks/exhaustive-deps
  // Every damaged save, one after the other: one that cannot be put back does not stop the next.
  const [repairing, setRepairing] = useState(false);
  const repair = () => {
    if (repairing) return;
    setRepairing(true);
    let done = 0, last: unknown = null;
    damaged.reduce((p, id) => p.then(() => repairSave(id, edition)).then(() => { done++; }, (e) => { last = e; }), Promise.resolve())
      .then(() => reload())
      .then(() => { if (last) fail(last); else setNote({ text: t("saves.damaged.done", { count: done }) }); }, fail)
      .finally(() => { setRepairing(false); reloadFiles(); });
  };
  const doDeleteStates = (ids: string[]) => {
    ids.reduce((p, id) => p.then(() => deleteState(id, edition)), Promise.resolve())
      .then(() => setNote({ text: t("saves.states.deleted", { count: ids.length }) })).catch(fail).finally(reloadFiles);
  };

  /** Another version is played: its saves. Only the latest read counts: the saves of the version
   *  chosen before never replace the new one's. */
  const readVersion = useCallback(() => {
    const mine = ++reads.current;
    const code = editionRef.current;
    Promise.all([loadSaves(code), currentSave(code)]).then(([list, cur]) => {
      if (mine !== reads.current || code !== editionRef.current) return;
      setSaveList({ edition: code, list });
      setSaveId(firstSave(list, cur));
    }).catch(() => {});
  }, []);
  useEffect(() => { readVersion(); setSaveId(""); }, [edition, readVersion]);
  /** The game closed (it just wrote): the list again, and the save a new game created if any. */
  const readAfterGame = useCallback((fresh: string | null) => {
    const mine = ++reads.current;
    const code = editionRef.current;
    Promise.all([loadSaves(code), currentSave(code)]).then(([list, cur]) => {
      if (mine !== reads.current || code !== editionRef.current) return;
      setSaveList({ edition: code, list });
      setSaveId((id) => (fresh && list.some((s) => s.id === fresh) ? fresh : list.some((s) => s.id === id) ? id : firstSave(list, cur)));
    }).catch(() => {}).finally(reloadFiles); // the game may have made quick saves only
  }, [reloadFiles]);

  // Never reuse a confirmation or a file list from the previous edition.
  useEffect(() => {
    setConfirmDelete(null); setRenaming(null); setBackups(null); setRestoring(null);
    setTeams(null); setOtherImport(null); setFiles(null);
  }, [edition]);

  const open = !!(confirmDelete || renaming || backups || teams || files);
  const close = () => {
    if (restoring) { setRestoring(null); return; }
    setConfirmDelete(null); setRenaming(null); setBackups(null); setTeams(null); setFiles(null);
  };
  const dialogs = (
    <>
      {confirmDelete && <>
        <div className="veil" onClick={() => setConfirmDelete(null)} />
        <Confirm danger title={t("saves.deleteTitle")} ok={t("saves.delete")} onOk={() => doDelete(confirmDelete)} onCancel={() => setConfirmDelete(null)}
          text={ctr ? t("saves.setAsideText", { name: saveName(t, confirmDelete), folder: setAside3ds(confirmDelete.id) })
            : t("saves.deleteText", { name: saveName(t, confirmDelete) })} />
      </>}
      {otherImport && <>
        <div className="veil" onClick={() => setOtherImport(null)} />
        <Confirm safe title={t("saves.otherImportTitle")} ok={t("saves.importAnyway")}
          onOk={() => { const { path, edition: originalEdition } = otherImport; setOtherImport(null); if (dontAsk) stopAsking(); importFrom(path, originalEdition, true); }} onCancel={() => setOtherImport(null)}
          text={t("saves.otherImportText", { save: versionOf(t, otherImport.code), game: versionOf(t, game.id) })}>
          <DontAsk on={dontAsk} onChange={setDontAsk} />
        </Confirm>
      </>}
      {files === "deleted" && <>
        <div className="veil" onClick={() => setFiles(null)} />
        <DeletedSaves list={deletedSaves} onRestore={doRestore} onClose={() => setFiles(null)} folder3ds={ctr ? setAside3ds(game.stem ?? "ie3") : undefined} />
      </>}
      {files === "states" && <>
        <div className="veil" onClick={() => setFiles(null)} />
        <QuickSaves list={states} ctr={ctr} onDelete={doDeleteStates} onClose={() => setFiles(null)} />
      </>}
      {renaming && <>
        <div className="veil" onClick={() => setRenaming(null)} />
        <Prompt title={t("saves.renameTitle")} text={t("saves.renameText")} value={renaming.name ?? ""}
          placeholder={saveName(t, { ...renaming, name: undefined, copy: undefined })} onCancel={() => setRenaming(null)}
          onOk={(v) => { const id = renaming.id; setRenaming(null); renameSave(id, v, edition).then(() => reload(id)).then(() => setNote({ text: t("saves.renamed") })).catch(fail); }} />
      </>}
      {backups && !restoring && <>
        <div className="veil" onClick={() => setBackups(null)} />
        <Backups title={t("backups.titleOf", { name: saveName(t, backups.save) })} list={backups.list} onRestore={setRestoring} onClose={() => setBackups(null)} />
      </>}
      {teams && <>
        <div className="veil" onClick={() => setTeams(null)} />
        <SharedTeams list={teams.list} ctr={ctr} busy={teamsBusy} onClose={() => setTeams(null)}
          onShare={() => onTeamsOf(exportSharedTeam(teams.save.id, teams.save.team ?? "team", edition).then((done) => { if (done) setNote({ text: t("saves.teams.shared") }); }))}
          onAdd={() => { const { save } = teams; onTeamsOf(addSharedTeam(save.id, edition).then((done) => (done ? teamsChanged(save, ctr ? t("saves.teams.added3ds") : t("saves.teams.added")) : undefined))); }}
          onRemove={(place) => { const { save } = teams; onTeamsOf(removeSharedTeam(save.id, place, edition).then(() => teamsChanged(save, t("saves.teams.removed")))); }} />
      </>}
      {restoring && <>
        <div className="veil" onClick={() => setRestoring(null)} />
        <Confirm title={t("backups.restoreTitle")} ok={t("backups.restore")} onCancel={() => setRestoring(null)}
          text={t("backups.restoreText", { name: backups ? saveName(t, backups.save) : "" })}
          onOk={() => { const b = restoring; setRestoring(null); setBackups(null);
            restoreBackup(b.id, edition).then((id) => reload(id)).then(() => setNote({ text: t("backups.restored") })).catch(fail); }} />
      </>}
    </>
  );
  return {
    saves, save, pick: setSaveId, reload, readVersion, readAfterGame, actions: saveActions,
    warnOther, stopAsking, deleted: deletedSaves?.length ?? 0, states: states?.length ?? 0,
    // Those the game still loads: the only trace of a game never saved in its own menu.
    // None with a damaged save: that one was made in the game, and « Repair » comes first.
    usableStates: damaged.length ? 0 : states?.filter((s) => !s.damaged && !s.outdated).length ?? 0, damaged: repairing ? 0 : damaged.length, repair, openFiles: setFiles, open, close, dialogs,
  };
}
