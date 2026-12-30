import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { launcherSettings, setLauncherSettings } from "../../data/source";
import type { Game } from "../../data/types";
import { inTauri } from "../../lib/backend";
import { accountConsents, cloudErrorText, GAME_STARTED, isOtherIe2Edition, isTermsNotAccepted, legalNotices, type LegalNotice, onlinePlay, onlineQueueLeave, onlineSaveProgress, type OnlineCharacter, type OnlinePlayState, type OnlineSaveProgress } from "../../lib/cloud";
import { useMounted } from "../account/useRequest";
import { onlineQueueRun } from "../../lib/onlineQueue";
import { onlineSaveGate, type OnlineSaveTarget } from "../../lib/onlineSaveScope";

type Phase = "idle" | "checking" | "queued" | "cancelling" | "playing" | "saving";

/** How often the window asks again while the server is full (the place is kept meanwhile). */
const ONLINE_QUEUE_RETRY_MS = 5000;

/** « Play online »: one action that does every step (checks, queue, ticket, game), then the save
 *  sent back. `onSaved`: the server has a newer save of the character. */
export function useOnlinePlay({ game, character, onSaved }: { game: Game; character: OnlineCharacter | null | undefined; onSaved: () => void }) {
  const { t } = useTranslation();
  const mounted = useMounted();
  const [playPhase, setPlayPhase] = useState<Phase>("idle");
  const [playQueue, setPlayQueue] = useState<OnlinePlayState | null>(null);
  const [playError, setPlayError] = useState<string | null>(null);
  const [playNote, setPlayNote] = useState<string | null>(null);
  // The online save during the session: sent each time the game saves (at most every 3 minutes).
  const [saveProgress, setSaveProgress] = useState<OnlineSaveProgress | null>(null);
  const queueRun = useRef<ReturnType<typeof onlineQueueRun<OnlinePlayState>> | null>(null);
  const checking = useRef(false);
  const [gate] = useState(onlineSaveGate);
  const target: OnlineSaveTarget | null = character ? { game: character.game, characterId: character.id } : null;
  const targetKey = target ? JSON.stringify([target.game, target.characterId]) : "";
  // Reject the old scope even during the render before its effect cleanup.
  gate.select(target);
  const [shownTarget, setShownTarget] = useState(targetKey);
  const launchToken = useRef<number | null>(null);
  const latest = useRef({ t, onSaved });
  latest.current = { t, onSaved };

  // Feu ↔ Glace: one game, one world; the launcher warns before playing (never blocks), unless
  // the player ticked « Don't show this message again » (Settings › Advanced turns it back on).
  const [editionAsk, setEditionAsk] = useState(false);
  const [editionDontAsk, setEditionDontAsk] = useState(false);

  // The current terms, when they are not accepted yet: asked before going online, nowhere else.
  const [terms, setTerms] = useState<LegalNotice | null>(null);
  const termsToAccept = () => accountConsents()
    .then((c) => legalNotices(c).find((n) => n.docKind === "terms") ?? null)
    // No answer: the server has the last word when it opens the game.
    .catch(() => null);

  // The native snapshot includes revision and the final result, so even a
  // very short session finishing before its launch IPC reply is recoverable.
  const applySnapshot = (p: OnlineSaveProgress, outcomes: boolean) => {
    setSaveProgress(p);
    if (!outcomes || !gate.owns()) return;
    const r = p.finalResult;
    if (r) {
      if (!r.ok && r.retryInSecs) {
        setPlayPhase("saving");
        setPlayError(latest.current.t("online.play.saveRetry", { seconds: r.retryInSecs }));
        return;
      }
      setPlayPhase("idle");
      if (r.ok) setPlayError(null);
      if (r.ok && !r.unchanged) setPlayNote(latest.current.t("online.play.saved"));
      else if (!r.ok) setPlayError(latest.current.t("online.play.saveFailed", { error: cloudErrorText(r.error ?? "", latest.current.t) }));
      latest.current.onSaved();
    } else if (p.state === "uploaded") {
      latest.current.onSaved();
    }
  };

  const refreshSnapshot = (expected: OnlineSaveTarget, outcomes: boolean, stillMounted = () => true) => {
    const stamp = gate.stamp();
    void onlineSaveProgress(expected).then(p => {
      if (p && stillMounted() && mounted.current && gate.snapshot(p, stamp)) applySnapshot(p, outcomes);
    }).catch(() => {});
  };

  const endAttempt = (token: number) => {
    if (gate.cancel(token)) {
      launchToken.current = null;
      checking.current = false;
    }
  };

  // One launch owns the retry timer and pending native operation. A late
  // response cannot restart a cancelled queue or hide a game already started.
  const attemptPlay = (token: number) => {
    if (queueRun.current?.active() || !character || !target || !gate.awaiting(token)) return;
    setPlayError(null);
    setPlayNote(null);
    setPlayPhase("checking");
    const run = onlineQueueRun<OnlinePlayState>({
      request: () => onlinePlay({ cartridge: game.id, characterId: character.id }), leave: onlineQueueLeave,
      schedule: (retry) => { const timer = window.setTimeout(retry, ONLINE_QUEUE_RETRY_MS); return () => window.clearTimeout(timer); },
      queued: (state) => { if (mounted.current && gate.awaiting(token)) { setPlayQueue(state); setPlayPhase("queued"); } },
      started: (state) => {
        // The native game started even if this hub was closed during admission.
        window.dispatchEvent(new Event(GAME_STARTED));
        if (!mounted.current || !gate.awaiting(token)) return;
        if (!gate.started(state.scope, token)) {
          endAttempt(token);
          setPlayQueue(null); setPlayPhase("idle");
          setPlayError(t("account.errors.badResponse"));
          return;
        }
        launchToken.current = null;
        setPlayQueue(null);
        setPlayPhase("playing");
        refreshSnapshot(target, true);
      },
      cancelling: () => { if (mounted.current && gate.awaiting(token)) setPlayPhase("cancelling"); },
      cancelled: () => {
        if (!mounted.current || !gate.awaiting(token)) return;
        endAttempt(token);
        setPlayPhase("idle"); setPlayQueue(null); setPlayNote(t("online.play.leftQueue"));
      },
      failed: (e) => {
        if (!mounted.current || !gate.awaiting(token)) return;
        setPlayQueue(null);
        if (isTermsNotAccepted(e)) {
          setPlayPhase("checking");
          void termsToAccept().then((notice) => {
            if (!mounted.current || !gate.awaiting(token)) return;
            setPlayPhase("idle");
            if (notice) setTerms(notice);
            else { endAttempt(token); setPlayError(cloudErrorText(e, t)); }
          });
        } else {
          endAttempt(token);
          setPlayPhase("idle");
          setPlayError(cloudErrorText(e, t));
        }
      },
    });
    queueRun.current = run;
    run.start();
  };

  // The legal and edition confirmations also belong to the initial target.
  // Suspend earlier session results from the very beginning of this attempt.
  const startPlay = async () => {
    if (checking.current || queueRun.current?.active() || playPhase !== "idle" || terms || editionAsk || !character) return;
    const token = gate.begin();
    if (token === null) return;
    launchToken.current = token;
    checking.current = true;
    setSaveProgress(null);
    setPlayError(null);
    setPlayNote(null);
    setPlayPhase("checking");
    const notice = await termsToAccept();
    if (!mounted.current || !gate.awaiting(token)) return;
    checking.current = false;
    if (notice) {
      setPlayPhase("idle");
      setTerms(notice);
      return;
    }
    await startAccepted(token);
  };

  const startAccepted = async (token: number) => {
    if (!gate.awaiting(token)) return;
    if (character && isOtherIe2Edition(game.id, character.cartridge)) {
      const warn = await launcherSettings().then((c) => c.warnOtherVersion !== false).catch(() => true);
      if (!mounted.current || !gate.awaiting(token)) return;
      if (warn) {
        setPlayPhase("idle");
        setEditionDontAsk(false);
        setEditionAsk(true);
        return;
      }
    }
    attemptPlay(token);
  };

  const playOtherEdition = () => {
    const token = launchToken.current;
    if (token === null || !gate.awaiting(token)) return;
    setEditionAsk(false);
    if (editionDontAsk) {
      launcherSettings().then((c) => setLauncherSettings({ ...c, warnOtherVersion: false })).catch(() => {});
    }
    attemptPlay(token);
  };

  const acceptedTerms = () => {
    const token = launchToken.current;
    if (token === null || !gate.awaiting(token)) return;
    setTerms(null);
    setPlayPhase("checking");
    void startAccepted(token);
  };

  const laterTerms = () => {
    const token = launchToken.current;
    if (token !== null) endAttempt(token);
    setTerms(null);
    setPlayPhase("idle");
    setPlayNote(t("account.legal.declined"));
  };

  const cancelEdition = () => {
    const token = launchToken.current;
    if (token !== null) endAttempt(token);
    setEditionAsk(false);
    setPlayPhase("idle");
  };
  const cancelQueue = async () => { await queueRun.current?.cancel(); };

  // Closing or changing character invalidates queries and callbacks before
  // the new UI can paint the old character's progress, error or result.
  useEffect(() => {
    queueRun.current?.dispose(); queueRun.current = null;
    launchToken.current = null; checking.current = false;
    setShownTarget(targetKey);
    setPlayPhase("idle"); setPlayQueue(null); setPlayError(null); setPlayNote(null);
    setSaveProgress(null); setTerms(null); setEditionAsk(false);
    if (!inTauri || !target) return;
    let off: (() => void) | null = null;
    let alive = true;
    // The final result is part of the same versioned snapshot. A separate
    // unscoped result listener would allow stale phase/error updates.
    void listen<OnlineSaveProgress>("online-save-progress", (ev) => {
      if (alive && mounted.current && gate.event(ev.payload)) applySnapshot(ev.payload, true);
    }).then((f) => {
      if (alive) { off = f; refreshSnapshot(target, false, () => alive); } else f();
    }).catch(() => { if (alive) refreshSnapshot(target, false, () => alive); });
    return () => { alive = false; off?.(); queueRun.current?.dispose(); };
  }, [targetKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => queueRun.current?.dispose(), []);

  const shown = shownTarget === targetKey;
  const visibleSave = shown && saveProgress && gate.current(saveProgress.scope) ? saveProgress : null;
  const saveFailing = !!visibleSave && (visibleSave.stopped || visibleSave.state === "error");
  return {
    phase: shown ? playPhase : "idle", queue: shown ? playQueue : null, error: shown ? playError : null, note: shown ? playNote : null,
    save: visibleSave, saveFailing,
    start: startPlay, cancel: cancelQueue,
    terms: { notice: shown ? terms : null, accepted: acceptedTerms, later: laterTerms },
    edition: { ask: shown && editionAsk, dontAsk: editionDontAsk, setDontAsk: setEditionDontAsk, playAnyway: playOtherEdition, cancel: cancelEdition },
  };
}
export type OnlinePlay = ReturnType<typeof useOnlinePlay>;
