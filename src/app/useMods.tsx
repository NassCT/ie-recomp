// The mods of the version played: the list, turning them on, installing, uninstalling, and the
// questions asked on the way. The dialogs come with them (App.tsx draws `dialogs`).
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Confirm, type Note } from "../components/Dialogs";
import { DeletedMods } from "../components/SaveFiles";
import { DontAsk } from "./DontAsk";
import { exportMod, installMod, loadDeletedMods, loadMods, moveMod, pickMod, restoreMod, setModEnabled, uninstallMod } from "../data/source";
import type { Game, Mod } from "../data/types";
import { OtherGameMod, type OtherGame } from "../components/OtherGameMod";
import { codesOf, type AddFor } from "../lib/cartridges";
import { errorCode, errorParams, errorText } from "../lib/errors";
import { inTauri } from "../lib/backend";
import { needsTrustPrompt, trustNative } from "../lib/nativeMods";

/** In the browser, "?othermod=BEEF,BEBF" shows the window of a mod made for these (screenshots). */
const startOther = (): OtherGame[] => {
  const codes = typeof location !== "undefined" && !inTauri ? new URLSearchParams(location.search).get("othermod") : null;
  return codes === null ? [] : [{ path: "", name: "Mod", game: codes, fits: codes, current: "YEEF" }];
};

/** `shown`: the Mods page is open (the mods are read again: one may have been dropped into the
 *  folder); `gameId`: the version played; `openGame` opens another one, true once it is the one played. */
export function useMods({ shown, gameId, games, setNote, openGame, addCartridge }: {
  shown: boolean; gameId: string; games: Game[]; setNote: (n: Note) => void;
  openGame: (id: string) => Promise<boolean>; addCartridge: (what: AddFor) => void;
}) {
  const { t } = useTranslation();
  const fail = (e: unknown) => setNote({ text: errorText(e, t), error: true });
  const [mods, setMods] = useState<Mod[]>([]);
  useEffect(() => { if (shown) loadMods().then(setMods).catch((e) => console.error("Could not read the mods", e)); }, [shown]);
  // A native mod (code) asks first, the first time each build of it is turned on (lib/nativeMods.ts).
  const [trustAsk, setTrustAsk] = useState<Mod | null>(null);
  const [trustDont, setTrustDont] = useState(false);
  const toggleMod = (id: string, on: boolean) => {
    const target = mods.find((m) => m.id === id);
    if (needsTrustPrompt(target, on)) { setTrustDont(false); setTrustAsk(target ?? null); return; }
    applyModToggle(id, on);
  };
  const applyModToggle = (id: string, on: boolean) => {
    setMods((list) => list.map((m) => (m.id === id ? { ...m, enabled: on } : m)));
    // Read again: an enabled mod goes last in the load order, and the conflicts change.
    setModEnabled(id, on).catch(fail).finally(() => { loadMods().then(setMods).catch(() => {}); });
  };
  const [uninstalling, setUninstalling] = useState<Mod | null>(null);
  const reloadMods = useCallback(() => loadMods().then(setMods), []);
  // The uninstalled mods (mods/.deleted/), read when the Mods page opens and after each change.
  const [deletedMods, setDeletedMods] = useState<Mod[] | null>(null);
  const [modBin, setModBin] = useState(false);
  const reloadDeletedMods = () => loadDeletedMods().then(setDeletedMods).catch(() => setDeletedMods([]));
  useEffect(() => { if (shown) void reloadDeletedMods(); }, [shown, gameId]);
  const onMoveMod = (id: string, step: 1 | -1) => moveMod(id, step).then(reloadMods).catch(fail);
  const onRestoreMod = (m: Mod) => restoreMod(m.id).then(reloadMods).then(() => { setNote({ text: t("mods.restored", { name: m.name }) }); return reloadDeletedMods(); }).catch(fail);
  // A mod of another game: a window says which, and can add it there.
  // Several dropped at once are said one after the other.
  const [otherGames, setOtherGames] = useState<OtherGame[]>(startOther);
  const otherGame = otherGames[0];
  const nextOther = () => setOtherGames((l) => l.slice(1));
  const onInstallMod = useCallback(async (given?: string) => {
    let path: string | null = null;
    try {
      path = given ?? await pickMod();
      if (!path) return;
      const r = await installMod(path);
      setMods(await loadMods());
      setNote({ text: t(r.replaced ? "mods.replacedDone" : "mods.installDone", { name: r.name }) });
    } catch (e) {
      if (path && errorCode(e) === "mods.otherGame") {
        const other = { path, name: "", game: "", fits: "", current: "", ...errorParams(e) };
        setOtherGames((l) => [...l.filter((o) => o.path !== other.path), other]);
      }
      else setNote({ text: errorText(e, t), error: true });
    }
  }, [setNote, t]);
  const addToGame = async (g: Game) => {
    // The others waiting that fit this game go with it.
    const here = otherGames.filter((o) => o === otherGame || codesOf(o.fits).includes(g.id));
    setOtherGames((l) => l.filter((o) => !here.includes(o)));
    if (!await openGame(g.id)) return;
    for (const o of here) await onInstallMod(o.path);
  };
  const onExportMod = (m: Mod) => exportMod(m.id).then((done) => { if (done) setNote({ text: t("mods.exported", { name: m.name }) }); }).catch(fail);
  const doUninstall = (m: Mod) => {
    setUninstalling(null);
    uninstallMod(m.id).then(reloadMods).then(() => { setNote({ text: t("mods.uninstalled", { name: m.name }) }); return reloadDeletedMods(); }).catch(fail);
  };

  const open = !!(trustAsk || uninstalling || modBin || otherGame);
  const close = () => { setTrustAsk(null); setUninstalling(null); setModBin(false); setOtherGames([]); };
  const dialogs = (
    <>
      {modBin && <>
        <div className="veil" onClick={() => setModBin(false)} />
        <DeletedMods list={deletedMods} onRestore={onRestoreMod} onClose={() => setModBin(false)} />
      </>}
      {trustAsk?.native && <>
        <div className="veil" onClick={() => setTrustAsk(null)} />
        <Confirm safe title={t("mods.native.trustTitle", { name: trustAsk.name })} ok={t("mods.native.trustOk")}
          onOk={() => { const m = trustAsk; setTrustAsk(null); if (trustDont && m.native) trustNative(m.native.hash); applyModToggle(m.id, true); }}
          onCancel={() => setTrustAsk(null)} text={t("mods.native.trustText")}>
          <p className="native-trust-hooks">{t("mods.native.trustHooks", { count: trustAsk.native.hooks.reduce((n, h) => n + h.targets.length, 0) })}</p>
          <DontAsk on={trustDont} onChange={setTrustDont} />
        </Confirm>
      </>}
      {otherGame && <>
        <div className="veil" onClick={nextOther} />
        <OtherGameMod key={otherGame.path} mod={otherGame} games={games} onAdd={(g) => void addToGame(g)}
          onCartridge={(what) => { setOtherGames([]); addCartridge(what); }} onClose={nextOther} />
      </>}
      {uninstalling && <>
        <div className="veil" onClick={() => setUninstalling(null)} />
        <Confirm danger title={t("mods.uninstallTitle")} ok={t("mods.uninstall")} onOk={() => doUninstall(uninstalling)} onCancel={() => setUninstalling(null)}
          text={t("mods.uninstallText", { name: uninstalling.name })} />
      </>}
    </>
  );
  return {
    mods, reload: reloadMods, toggle: toggleMod, install: onInstallMod, uninstall: setUninstalling, move: onMoveMod, share: onExportMod,
    deleted: deletedMods?.length ?? 0, openDeleted: () => setModBin(true), open, close, dialogs,
  };
}
