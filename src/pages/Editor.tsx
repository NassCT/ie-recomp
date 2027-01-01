import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Act, Empty, PageTitle, Sk } from "../components/ui";
import { editorTabs, ModsMenu, type ModsWays } from "../components/SideMenu";
import { LineIcon } from "../icons/Icon";
import { TableToolsNotice } from "../components/TableToolsNotice";
import type { MobileCartridgeLink } from "../components/MobileCartridge";
import { isIe3, tableToolState, type TableToolState } from "../lib/randomizer";
import { isAndroidLauncher } from "../lib/mobile";
import { editor3dsData, editor3dsSave, editorData, editorSave, gameName } from "../data/source";
import type { Game, Save } from "../data/types";
import { sameValue } from "../lib/editor3ds";
import { bookOf, bookOf3ds, changedIds, emptyDraft, kinds, listsTo3ds, pendingCount, redo, savedLists, step, undo, withRecord, type Book, type Draft, type Kind, type Tables } from "../lib/editorBook";
import { showEditorPane } from "../lib/editorTouch";
import { isUnlinkedCartridgeError, errorText } from "../lib/errors";
import { facesOf } from "../lib/faces";
import { languageName } from "../lib/format";
import { modalOpen } from "../lib/nav";
import { ChangesTab } from "./editor/ChangesTab";
import { Editing, type EditorContext, type EditorTab, type EditorTarget } from "./editor/context";
import { MatchesTab } from "./editor/MatchesTab";
import { MovesTab } from "./editor/MovesTab";
import { PlayersTab } from "./editor/PlayersTab";
import { ShopsTab } from "./editor/ShopsTab";
import { TeamsTab } from "./editor/TeamsTab";

// The editor (roadmap 4.3.b, 7.6): players, teams, matches, special techniques and shops of the player's
// own cartridge, changed here and kept as a mod (Rust editor.rs, editor_3ds.rs). The three games share
// these pages (lib/editorBook.ts).

/** The records of a page of the editor: one without any is not listed. */
const kindOf: Partial<Record<EditorTab, Kind>> = { players: "players", teams: "teams", matches: "matches", moves: "techniques", shops: "shops" };

/** Changes not saved yet stay while the player looks at another page of the launcher. */
const drafts = new Map<string, Draft>();
/** What each kind of record was last on, for the visit. */
const visits = new Map<string, Map<string, unknown>>();

/** `open`: the record the wiki leads to, a new object each time. */
export function Editor({ game, chosenSave, running = false, onNote, open, ways, toolState = tableToolState(game, isAndroidLauncher()), cartridgeLink, onPrepare }: {
  game: Game;
  ways: ModsWays;
  toolState?: TableToolState; cartridgeLink?: MobileCartridgeLink; onPrepare?: () => void;
  /** The save chosen on the Saves page: the techniques a player already knows are changed there. */
  chosenSave?: Save | null;
  running?: boolean;
  onNote: (n: { text: string; error?: boolean }) => void;
  open?: EditorTarget | null;
}) {
  const { t, i18n } = useTranslation();
  const ctr = isIe3(game);
  // The language the names of Inazuma Eleven 3 are changed in: the launcher's at first.
  const [lang, setLang] = useState(() => (visits.get(game.id)?.get("lang") as string | undefined) ?? i18n.language);
  const key = ctr ? `${game.id} ${lang}` : game.id;
  const [book, setBook] = useState<Book | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState<Draft>(emptyDraft);
  const kept = useMemo(() => { const m = visits.get(game.id) ?? new Map<string, unknown>(); visits.set(game.id, m); return m; }, [game.id]);
  const [at, setAt] = useState<EditorTarget>(() => open ?? (kept.get("at") as EditorTarget | undefined) ?? { tab: "players" });
  const [jump, setJump] = useState(0);

  const read = useCallback(async () => (ctr ? bookOf3ds(await editor3dsData(lang, game.id)) : bookOf(await editorData(game.id))), [ctr, lang, game.id]);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => {
    let alive = true;
    setBook(null); setError(null); setSaveError(null);
    // A checked edition and its required source must both be verified.
    if (toolState !== "ready") return;
    facesOf(game.id);
    read().then((b) => { if (alive) { setDraft(drafts.get(key) ?? emptyDraft); setBook(b); } }).catch((e) => { if (alive) setError(e ?? "?"); });
    return () => { alive = false; };
  }, [ctr, game.id, toolState, key, read]);
  // Nothing changes while a save runs: what it reads back takes the place of the draft.
  const saving = useRef(false);
  const main = useRef<HTMLDivElement>(null);
  const put = useCallback((change: (d: Draft) => Draft) => { if (!saving.current) setDraft((d) => { const n = change(d); drafts.set(key, n); return n; }); }, [key]);

  const { edits } = draft;
  const byId = useMemo(() => book && Object.fromEntries(kinds.map((k) => [k, { now: new Map(book.now[k].map((x) => [x.id, x])), game: new Map(book.original[k].map((x) => [x.id, x])) }])) as unknown as { [K in Kind]: { now: Map<number, Tables[K]>; game: Map<number, Tables[K]> } }, [book]);
  // What the launcher asked to open is opened once: not again when the names are read in another language.
  const opened = useRef<EditorTarget | null | undefined>(null);
  const go = useCallback((to: EditorTarget, reveal = true) => {
    kept.set("at", to); kept.set(`last.${to.tab}`, to); setAt(to); setJump((n) => n + 1);
    if (reveal && to.id !== undefined) showEditorPane("detail");
  }, [kept]);
  const choose = (tab: EditorTab) => { opened.current = open; go((kept.get(`last.${tab}`) as EditorTarget | undefined) ?? { tab }, false); };
  useEffect(() => {
    if (!open || !book || opened.current === open) return;
    opened.current = open;
    const id = open.uid !== undefined ? book.now.players.find((p) => p.uid === open.uid)?.id : open.id;
    go(id === undefined ? (kept.get(`last.${open.tab}`) as EditorTarget | undefined) ?? { tab: open.tab } : { tab: open.tab, id }, id !== undefined);
  }, [open, book === null, go]); // eslint-disable-line react-hooks/exhaustive-deps

  const context = useMemo((): EditorContext | null => {
    if (!book || !byId) return null;
    const get = <K extends Kind>(kind: K, id: number) => (edits[kind]?.get(id) ?? byId[kind].now.get(id)) as Tables[K] | undefined;
    const lists = new Map<Kind, unknown>();
    return {
      book, get, at, go, jump, kept,
      list: <K extends Kind>(kind: K) => {
        if (!lists.has(kind)) lists.set(kind, edits[kind]?.size ? book.now[kind].map((x) => edits[kind]!.get(x.id) ?? x) : book.now[kind]);
        return lists.get(kind) as Tables[K][];
      },
      before: (kind, id) => byId[kind].game.get(id) ?? byId[kind].now.get(id),
      changed: Object.fromEntries(kinds.map((k) => [k, changedIds(book, edits, k)])) as Record<Kind, Set<number>>,
      unsaved: (kind, id) => !!edits[kind]?.has(id),
      edit: (kind, id, change, field) => put((d) => {
        const now = (d.edits[kind]?.get(id) ?? byId[kind].now.get(id)) as Tables[typeof kind] | undefined;
        if (!now) return d;
        const next = structuredClone(now);
        change(next);
        return sameValue(now, next) ? d : step(d, withRecord(book, d.edits, kind, next), field ? `${kind}.${id}.${field}` : "", Date.now());
      }),
      reset: (kind, id) => { const g = byId[kind].game.get(id) ?? byId[kind].now.get(id); if (g) put((d) => step(d, withRecord(book, d.edits, kind, structuredClone(g)), "", Date.now())); },
      pick: (id) => { const to = { ...at, id }; kept.set("at", to); kept.set(`last.${at.tab}`, to); setAt(to); },
    };
  }, [book, byId, edits, at, go, jump, kept, put]);

  const pending = pendingCount(edits);
  const save = async () => {
    if (toolState !== "ready" || !book || busy || saving.current || !(pending || book.again)) return;
    setBusy(true); setSaveError(null); saving.current = true;
    try {
      const l = savedLists(book, edits);
      let n: number;
      if (book.names) {
        const x = listsTo3ds(l);
        const opt = <T,>(k: Kind, v: T[]) => (book.can[k] ? v : undefined);
        n = await editor3dsSave(book.names.lang, x.players, x.techniques, x.teams, book.names.text, {
          items: opt("items", x.items), shops: opt("shops", x.shops), formations: opt("formations", x.formations),
          matches: opt("matches", x.matches), rules: opt("rules", x.rules),
        }, game.id);
      }
      else n = await editorSave(l.players, l.techniques, l.teams, l.matches, l.items, l.shops, l.rules, l.formations, game.id);
      if (!mounted.current) {
        // Saving finished in its original edition after the player left the
        // editor. Never erase a newer visit's draft or load another game.
        if (drafts.get(key) === draft) drafts.delete(key);
        return;
      }
      const b = await read();
      if (!mounted.current) { if (drafts.get(key) === draft) drafts.delete(key); return; }
      if (drafts.get(key) === draft) drafts.delete(key);
      setBook(b); setDraft(emptyDraft);
      onNote({ text: n ? t("editor.saved", { count: n }) : t("editor.savedNone") });
    } catch (e) {
      if (mounted.current) {
        if (isUnlinkedCartridgeError(e)) setError(e);
        setSaveError(errorText(e, t));
      }
    } finally {
      saving.current = false;
      if (mounted.current) setBusy(false);
    }
  };
  // Every record back to the game's values, saved only with Save.
  const resetAll = () => book && put((d) => step(d, kinds.reduce((e, k) => {
    const taken = (d.edits[k]?.size ? { ...e, [k]: undefined } : e);
    return book.original[k].reduce((x, r) => withRecord(book, x, k, structuredClone(r)), taken);
  }, d.edits), "", Date.now()));

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.isComposing || e.keyCode === 229 || modalOpen()) return;
      const k = e.key.toLowerCase();
      // In a search box, undo is the browser's: it takes back what was typed.
      if (k !== "s" && (e.target as Element).closest?.(".find")) return;
      if (k === "s") void save();
      else if (k === "z" && !e.shiftKey) put(undo);
      else if (k === "y" || (k === "z" && e.shiftKey)) put(redo);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const title = t("editor.title");
  // What stands in the place of the records: the other pages stay one press away.
  const page = (what: ReactNode) => <><PageTitle title={title} /><div className="page work"><ModsMenu on={at.tab} ways={{ ...ways, onEditor: choose }} into={main} /><div className="vp work-main work-note" ref={main}>{what}</div></div></>;
  if (toolState === "unsupported" && game.platform !== "3ds" && game.game !== "iego") return (
    page(<Empty icon="lock" title={t("editor.regionTitle", { region: game.region })} text={t("editor.regionText", { game: gameName(t, game), region: game.region })} />)
  );
  if (toolState !== "ready") return page(<TableToolsNotice state={toolState} link={cartridgeLink} onPrepare={onPrepare} />);
  if (isUnlinkedCartridgeError(error)) return page(<TableToolsNotice state="needsCartridge" link={cartridgeLink} onPrepare={onPrepare} />);
  if (error != null) return page(<Empty icon="pen" title={t("editor.unavailable")} text={errorText(error, t)} />);
  if (!book || !context) return page(<p className="note">{t("editor.loading")}</p>);

  const shown = editorTabs.filter(([k]) => !kindOf[k] || book.now[kindOf[k]].length > 0), tab = shown.some(([k]) => k === at.tab) ? at.tab : shown[0][0];
  const total = kinds.reduce((n, k) => n + context.changed[k].size, 0);
  return (
    <Editing.Provider value={context}>
      <PageTitle title={title} className="settings-ttl">{book.names && book.names.langs.length > 1 && <label className="ed-lang" title={pending ? t("editor.ie3LangPending") : t("editor.ie3LangNote", { lang: languageName(book.names.lang) })}>{t("editor.ie3NamesIn")}
        <select data-list value={book.names.lang} disabled={pending > 0 || busy} onChange={(e) => { kept.set("lang", e.target.value); setLang(e.target.value); }}>{book.names.langs.map((l) => <option key={l} value={l}>{languageName(l)}</option>)}</select></label>}</PageTitle>
      <div className="page work"><ModsMenu on={tab} ways={{ ...ways, onEditor: choose }} tabs={shown} changes={total} into={main} />
      <div className="vp work-main" ref={main}>
      <div className="wk ed" inert={busy} aria-busy={busy}>
        <h2 className="sr-only">{t(shown.find(([k]) => k === tab)![2])}</h2>
        {tab === "players" && <PlayersTab gameCode={game.id} save={chosenSave} running={running} />}
        {tab === "teams" && <TeamsTab />}
        {tab === "matches" && <MatchesTab gameCode={game.id} />}
        {tab === "moves" && <MovesTab gameCode={game.id} />}
        {tab === "shops" && <ShopsTab game={game} />}
        {tab === "changes" && <ChangesTab onResetAll={resetAll} />}
      </div>
      <div className="work-bar editor-work-bar">
        <p className={saveError ? "err" : undefined} role={saveError ? "alert" : "status"}>{saveError ?? (pending ? t("editor.toSave", { count: pending }) : t(book.again ? "editor.saveAgain" : "editor.allSaved"))}{saveError && <button type="button" className="wk-clear" title={t("app.close")} aria-label={t("app.close")} onClick={() => setSaveError(null)}><LineIcon name="x" /></button>}</p>
        <Sk size="sm" title="Ctrl Z" disabled={!draft.past.length || busy} onClick={() => put(undo)}>{t("editor.undo")}</Sk>
        <Sk size="sm" title="Ctrl Y" disabled={!draft.future.length || busy} onClick={() => put(redo)}>{t("editor.redo")}</Sk>
        <Act compact icon="save" label={t(busy ? "editor.saving" : "editor.saveAct")} busy={busy} disabled={!pending && !book.again} onClick={() => void save()} />
      </div>
      </div></div>
    </Editing.Provider>
  );
}
