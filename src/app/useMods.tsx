// The mods of the version played: the list, turning them on, installing, uninstalling, and the
// questions asked on the way. The dialogs come with them (App.tsx draws `dialogs`).
import { useCallback, useEffect, useRef, useState } from "react";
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
import { nativeBlocked, needsTrustPrompt, trustNative } from "../lib/nativeMods";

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
  // The list and all confirmations belong to an edition, never whichever
  // edition happens to be selected after a picker or slow native response.
  const active = useRef(gameId);
  active.current = gameId;
  const [modState, setModState] = useState<{ code: string; list: Mod[] }>({ code: gameId, list: [] });
  const mods = modState.code === gameId ? modState.list : [];
  const reloadMods = useCallback(async (code = gameId) => {
    const list = await loadMods(code);
    if (active.current === code) setModState({ code, list });
  }, [gameId]);
  useEffect(() => { if (shown) void reloadMods().catch((e) => console.error("Could not read the mods", e)); }, [shown, reloadMods]);
  // Native code trust is tied to the exact edition and mod hash shown to the player.
  const [trustAsk, setTrustAsk] = useState<{ mod: Mod; code: string } | null>(null);
  const [trustDont, setTrustDont] = useState(false);
  const applyModToggle = (m: Mod, on: boolean, code: string) => {
    if (active.current === code) setModState((view) => view.code === code ? { ...view, list: view.list.map((x) => x.id === m.id ? { ...x, enabled: on } : x) } : view);
    setModEnabled(m.id, on, code, m.native?.hash ?? null).catch(fail).finally(() => { void reloadMods(code).catch(() => {}); });
  };
  const toggleMod = (id: string, on: boolean) => {
    const target = mods.find((m) => m.id === id);
    if (!target || (on && nativeBlocked(target))) return;
    if (needsTrustPrompt(target, on)) { setTrustDont(false); setTrustAsk({ mod: target, code: gameId }); return; }
    applyModToggle(target, on, gameId);
  };
  const [uninstalling, setUninstalling] = useState<{ mod: Mod; code: string } | null>(null);
  const [deletedState, setDeletedState] = useState<{ code: string; list: Mod[] } | null>(null);
  const deletedMods = deletedState?.code === gameId ? deletedState.list : null;
  const [modBin, setModBin] = useState<string | null>(null);
  const reloadDeletedMods = useCallback(async (code = gameId) => {
    try {
      const list = await loadDeletedMods(code);
      if (active.current === code) setDeletedState({ code, list });
    } catch { if (active.current === code) setDeletedState({ code, list: [] }); }
  }, [gameId]);
  useEffect(() => { if (shown) void reloadDeletedMods(); }, [shown, reloadDeletedMods]);
  useEffect(() => { setTrustAsk(null); setUninstalling(null); setModBin(null); }, [gameId]);
  const onMoveMod = (id: string, step: 1 | -1) => moveMod(id, step, gameId).then(() => reloadMods(gameId)).catch(fail);
  const onRestoreMod = (m: Mod, code: string) => restoreMod(m.id, code).then(() => reloadMods(code)).then(() => {
    if (active.current === code) setNote({ text: t("mods.restored", { name: m.name }) });
    return reloadDeletedMods(code);
  }).catch(fail);
  // A mod of another game: a window says which, and can add it there.
  // Several dropped at once are said one after the other.
  const [otherGames, setOtherGames] = useState<OtherGame[]>(startOther);
  const otherGame = otherGames[0];
  const nextOther = () => setOtherGames((l) => l.slice(1));
  const onInstallMod = useCallback(async (given?: string, code = gameId) => {
    let path: string | null = null;
    try {
      path = given ?? await pickMod();
      if (!path) return;
      const r = await installMod(path, code);
      await reloadMods(code);
      if (active.current === code) setNote({ text: t(r.replaced ? "mods.replacedDone" : "mods.installDone", { name: r.name }) });
    } catch (e) {
      if (path && active.current === code && errorCode(e) === "mods.otherGame") {
        const other = { path, name: "", game: "", fits: "", current: "", ...errorParams(e) };
        setOtherGames((l) => [...l.filter((o) => o.path !== other.path), other]);
      }
      else setNote({ text: errorText(e, t), error: true });
    }
  }, [setNote, t, gameId, reloadMods]);
  const addToGame = async (g: Game) => {
    // The others waiting that fit this game go with it.
    const here = otherGames.filter((o) => o === otherGame || codesOf(o.fits).includes(g.id));
    setOtherGames((l) => l.filter((o) => !here.includes(o)));
    if (!await openGame(g.id)) return;
    for (const o of here) await onInstallMod(o.path, g.id);
  };
  const onExportMod = (m: Mod) => exportMod(m.id, gameId).then((done) => { if (done && active.current === gameId) setNote({ text: t("mods.exported", { name: m.name }) }); }).catch(fail);
  const doUninstall = ({ mod: m, code }: { mod: Mod; code: string }) => {
    setUninstalling(null);
    uninstallMod(m.id, code).then(() => reloadMods(code)).then(() => {
      if (active.current === code) setNote({ text: t("mods.uninstalled", { name: m.name }) });
      return reloadDeletedMods(code);
    }).catch(fail);
  };

  const open = !!(trustAsk || uninstalling || modBin || otherGame);
  const close = () => { setTrustAsk(null); setUninstalling(null); setModBin(null); setOtherGames([]); };
  const dialogs = (
    <>
      {modBin === gameId && <>
        <div className="veil" onClick={() => setModBin(null)} />
        <DeletedMods list={deletedMods} onRestore={(m) => onRestoreMod(m, modBin)} onClose={() => setModBin(null)} />
      </>}
      {trustAsk?.mod.native && trustAsk.code === gameId && <>
        <div className="veil" onClick={() => setTrustAsk(null)} />
        <Confirm safe title={t("mods.native.trustTitle", { name: trustAsk.mod.name })} ok={t("mods.native.trustOk")}
          onOk={() => { const { mod: m, code } = trustAsk; setTrustAsk(null); if (trustDont && m.native) trustNative(m.native.hash); applyModToggle(m, true, code); }}
          onCancel={() => setTrustAsk(null)} text={t("mods.native.trustText")}>
          <p className="native-trust-hooks">{t("mods.native.trustHooks", { count: trustAsk.mod.native.hooks.reduce((n, h) => n + h.targets.length, 0) })}</p>
          <DontAsk on={trustDont} onChange={setTrustDont} />
        </Confirm>
      </>}
      {otherGame && <>
        <div className="veil" onClick={nextOther} />
        <OtherGameMod key={otherGame.path} mod={otherGame} games={games} onAdd={(g) => void addToGame(g)}
          onCartridge={(what) => { setOtherGames([]); addCartridge(what); }} onClose={nextOther} />
      </>}
      {uninstalling && uninstalling.code === gameId && <>
        <div className="veil" onClick={() => setUninstalling(null)} />
        <Confirm danger title={t("mods.uninstallTitle")} ok={t("mods.uninstall")} onOk={() => doUninstall(uninstalling)} onCancel={() => setUninstalling(null)}
          text={t("mods.uninstallText", { name: uninstalling.mod.name })} />
      </>}
    </>
  );
  return {
    mods, reload: reloadMods, toggle: toggleMod, install: onInstallMod, uninstall: (m: Mod) => setUninstalling({ mod: m, code: gameId }), move: onMoveMod, share: onExportMod,
    deleted: deletedMods?.length ?? 0, openDeleted: () => setModBin(gameId), open, close, dialogs,
  };
}
