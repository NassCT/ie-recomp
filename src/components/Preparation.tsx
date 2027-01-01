// First launch and game preparation (roadmap 2.3.e-6): drop the cartridge, then follow the
// building of the game (Rust side: src-tauri/src/prepare.rs).
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, Bar, Sk, Tag } from "./ui";
import { Icon, LineIcon } from "../icons/Icon";
import { UpdateProgress } from "./News";
import type { Running } from "../lib/updates";
import { inTauri } from "../lib/backend";
import { isAndroidLauncher } from "../lib/mobile";
import { errorText } from "../lib/errors";
import type { Game } from "../data/types";
import { Region } from "./ui";
import { cartridgeLanguages, size } from "../lib/format";
import { Compatible } from "./Cartridges";
import { cartridgeTitle, isComingSoon, otherThanAsked } from "../lib/cartridges";
import type { Prep, PrepActions } from "../lib/preparation";
import { gameName, gameOfCode, pickCartridge, readiness, type Kit3dsStatus, type Readiness } from "../data/source";

import { androidCompileMeasurement, CompilePace, elapsedLabel, elapsedMs, measuredPreparation, monotonicNow, phaseSteps, preparationPhase } from "../lib/preparation";

type Props = {
  /** Away from the home page, the preparation stays mounted but hidden: it keeps its state and
   *  follows the work in progress (otherwise, on return, it would think it started nothing). */
  visible: boolean;
  state: Readiness; returning: boolean;
  readinessUnknown?: boolean;
  onRetry?: () => void;
  onPickError?: (error: unknown) => void;
  /** The version shown: the one whose cartridge is kept, or asked for when `asks` (another
   *  version is installed: only this one's cartridge is taken). */
  game?: Game; asks?: boolean;
  /** Every version the launcher knows: the first run lists the cartridges it takes, with their
   *  region and language. */
  cartridges?: Game[];
  /** The preparation in progress, whatever started it (lib/preparation.ts): the drop zone here,
   *  the « Add a cartridge » dialog, a rebuild. Its `asked` says what a cartridge was added for:
   *  the screen says when the launcher recognised another version and filed it there. */
  prep: Prep & PrepActions;
  onImportInstall: () => void;
  onOpenLogs?: () => void;
  /** PC: puts the logs and the machine in one file to send. */
  onReport?: (error: string) => void;
  importingInstall?: boolean;
  /** Without a kit: the kit download (updates, updates.rs). */
  kit: { running: Running | null; error: string | null; onDownload: () => void };
  /** Inazuma Eleven 3 without its kit: the 3DS kit, once published (updates.rs, `kit3ds_status`).
   *  Offered, never downloaded on its own. */
  kit3ds?: { status: Kit3dsStatus | null; running: Running | null; error: string | null; onDownload: () => void };
};

export function Preparation({ visible, state, game, asks, cartridges = [], prep, returning, readinessUnknown = false, onRetry, onPickError, onImportInstall, onOpenLogs, onReport, importingInstall = false, kit, kit3ds }: Props) {
  const { t, i18n } = useTranslation();
  const { busy, step, error, detected, asked, cancelling, unknown, clock } = prep;
  const android = isAndroidLauncher();
  const [over, setOver] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const choosingRef = useRef(false);
  const current = useRef({ shown: game?.id ?? "", visible, busy, unknown, readinessUnknown });
  current.current = { shown: game?.id ?? "", visible, busy, unknown, readinessUnknown };
  const [readingTime, setReadingTime] = useState(monotonicNow);
  const pace = useRef(new CompilePace());
  useEffect(() => {
    if (!busy || !clock || clock.native) return;
    setReadingTime(monotonicNow());
    const timer = window.setInterval(() => setReadingTime(monotonicNow()), 1000);
    return () => window.clearInterval(timer);
  }, [busy, clock]);
  // The list of the cartridges taken, on the first run: closed until the player opens it.
  const [showAccepted, setShowAccepted] = useState(false);
  /** A cartridge given here is for the version shown (once another one is installed). */
  const start = (cartridge?: string) => prep.start(cartridge);
  const choose = () => {
    if (choosingRef.current || busy || unknown || readinessUnknown) return;
    const askedVersion = current.current.shown;
    choosingRef.current = true;
    setChoosing(true);
    pickCartridge().then((p) => {
      if (!p) return;
      const now = current.current;
      if (now.shown !== askedVersion || !now.visible || now.busy || now.unknown) {
        onPickError?.(t("prep.selectionChanged"));
        return;
      }
      start(p);
    }).catch((e) => onPickError?.(e)).finally(() => { choosingRef.current = false; setChoosing(false); });
  };

  // The cartridge dropped on the window.
  useEffect(() => {
    if (!inTauri || android || state !== "needsCartridge" || !visible || busy || unknown || readinessUnknown) return;
    let alive = true;
    let off: (() => void) | undefined;
    void import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) => {
        if (!alive) return undefined;
        return getCurrentWebview().onDragDropEvent((e) => {
          if (!alive) return;
          if (document.querySelector(".modal.report:not([hidden])")) return; // the bug report takes the pictures
          const p = e.payload;
          if (current.current.busy || current.current.unknown || !current.current.visible) return;
          if (p.type === "over" || p.type === "enter") setOver(true);
          else if (p.type === "leave") setOver(false);
          else if (p.type === "drop") { setOver(false); if (p.paths[0]) start(p.paths[0]); }
        });
      })
      .then((f) => {
        if (!f) return;
        if (alive) off = f;
        else f();
      })
      .catch(() => {});
    return () => { alive = false; off?.(); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state, busy, visible, unknown, readinessUnknown, android, game?.id]);

  // The game must be rebuilt (kit update): start right away, the cartridge is already there.
  // Once for the version shown: after a failure or a Cancel, the player starts it again.
  const auto = useRef<string | null>(null);
  const shown = game?.id ?? "";
  useEffect(() => {
    if (android || unknown || readinessUnknown) return;
    if (state !== "needsBuild" || !inTauri || auto.current === shown || busy || error) return;
    let alive = true;
    // `state` may still be the version's shown before: the Rust side says for this one.
    readiness().then((now) => { if (alive && now === "needsBuild") { auto.current = shown; start(); } }).catch(() => {});
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state, shown, busy, error, android, unknown, readinessUnknown]);

  // No kit yet: download it right away (only once on its own).
  const autoKit = useRef(false);
  useEffect(() => {
    if (state === "noSdk" && !busy && !unknown && !readinessUnknown && !kit.running && !kit.error && !autoKit.current) { autoKit.current = true; kit.onDownload(); }
  }, [state, kit, busy, unknown, readinessUnknown]);
  if (!busy && (unknown || readinessUnknown)) {
    return <div className="page prep" hidden={!visible}>
      <h2 className="prep-h">{t("prep.checkingTitle")}</h2>
      <p className="prep-sub" role="status">{t("prep.checkingText")}</p>
      <Act label={t("prep.checkAgain")} icon="refresh" onClick={() => { prep.refresh(); onRetry?.(); }} />
    </div>;
  }
  if (state === "noSdk" && !busy) {
    return (
      <div className="page prep" hidden={!visible}>
        <h2 className="prep-h">{t("prep.welcome")}</h2>
        <p className="prep-sub">{t("prep.kitDownloading")}</p>
        {kit.error && (
          <div className="prep-card err">
            <Icon name="info" />
            <div className="tx"><b>{t("prep.kitError")}</b><p>{errorText(kit.error, t)}</p></div>
          </div>
        )}
        {kit.running ? <div className="prep-run"><UpdateProgress running={kit.running} /></div>
          : <Act label={t(kit.error ? "prep.retry" : "prep.download")} icon={kit.error ? "refresh" : "import"} onClick={kit.onDownload} />}
      </div>
    );
  }

  // Inazuma Eleven 3 without a 3DS kit (decision of 2026-12-19): its cartridge is recognised and
  // kept, the game comes in its own release. The action stays visible, disabled. Once the 3DS kit
  // is published (game3ds-vX.Y.Z), its download is offered here; the game then prepares itself.
  if (state === "noGameKit" && !busy && game && isComingSoon(game)) {
    const k3 = kit3ds;
    const offer = !!k3 && (k3.status?.offer || !!k3.running || !!k3.error);
    return (
      <div className="page prep soon" hidden={!visible}>
        <h2 className="prep-h">{cartridgeTitle(game, "full", t)} <Region code={game.region} lang={cartridgeLanguages(game.languages)} /></h2>
        <div className="prep-tags">
          {!offer && <Tag tone="soon" size="lg" title={t("games.comingSoonHint")}>{t("games.comingSoon")}</Tag>}
        </div>
        {!offer && <p className="prep-sub">{t("prep.comingSoonText")}</p>}
        {offer && k3 && (<>
          {k3.status?.latest && <p className="prep-sub">{t("prep.kit3dsAvailable", { version: k3.status.latest })}</p>}
          {k3.error && (
            <div className="prep-card err">
              <Icon name="info" />
              <div className="tx"><b>{t("prep.kitError")}</b><p>{errorText(k3.error, t)}</p></div>
            </div>
          )}
          {k3.running ? <div className="prep-run"><UpdateProgress running={k3.running} /></div>
            : <Act label={t(k3.error ? "prep.retry" : "prep.kit3dsDownload")} icon={k3.error ? "refresh" : "import"} onClick={k3.onDownload} />}
        </>)}
        <Act label={t("saves.play")} disabled />
      </div>
    );
  }

  // A cartridge the kit does not build yet (a region, or IE1, the kit has no game for): kept,
  // waits for a kit that builds it.
  if (state === "noGameKit" && !busy) {
    const name = game ? gameName(t, game) : "";
    return (
      <div className="page prep" hidden={!visible}>
        <h2 className="prep-h">{t("prep.gameKitTitle", { game: name })} {game && <Region code={game.region} lang={cartridgeLanguages(game.languages)} />}</h2>
        <p className="prep-sub">{t("prep.gameKitText", { game: name, region: game?.region ?? "" })}</p>
      </div>
    );
  }

  const found = detected ? gameOfCode(detected) : undefined;
  // What the player chose it for: a half of Inazuma Eleven 2 ("Blizzard"), else the game.
  const from = asked?.from ? gameOfCode(asked.from) : undefined;
  const askedName = from ? gameName(t, from) : asked?.family ? t(`games.family.${asked.family}`, { defaultValue: asked.family }) : "";
  const phase = preparationPhase(step);
  const { fraction, files } = measuredPreparation(step, android);
  const nativeUnits = androidCompileMeasurement(step, android, unknown || cancelling);
  const elapsed = elapsedMs(clock, readingTime);
  const left = nativeUnits ? pace.current.left(nativeUnits.sourceBytesDone, nativeUnits.sourceBytesTotal, nativeUnits.completed, nativeUnits.reused, monotonicNow())
    : files ? pace.current.left(files.done, files.total, files.done, files.reused, monotonicNow()) : null;
  const stage = nativeUnits?.attempt === 2 ? t("prep.nativeRetry")
    : step?.step === "done" ? t("prep.finalizing") : step ? t(`prep.step.${step.step}`, { defaultValue: t("prep.step.start") }) : t("prep.step.start");
  // Unknown progress never becomes a numerical bar, and a completed sub-step
  // is never presented as 100% of the entire game preparation.
  const progress = fraction !== null && fraction < 1 ? Math.min(99, Math.floor(fraction * 100)) : null;

  if (busy) {
    return (
      <div className="page prep" hidden={!visible}>
        <h2 className="prep-h">{t(state === "needsBuild" && game?.built !== false && !prep.adding && !step?.step.match(/read|verify|copy|pack|extract/) ? "prep.rebuildTitle" : "prep.title")}</h2>
        <p className="prep-sub">{t(android ? "prep.mobileWait" : "prep.wait")}</p>
        {found && (
          <div className={`prep-found${otherThanAsked(asked, found) ? " other" : ""}`}>
            <Icon name={otherThanAsked(asked, found) ? "info" : "check"} />
            <div className="tx">
              <b>{t("cartridges.recognised", { game: cartridgeTitle(found, "full", t) })} <Region code={found.region} lang={cartridgeLanguages(found.languages)} /></b>
              {otherThanAsked(asked, found) && <p>{t("cartridges.filedAs", { asked: askedName, game: gameName(t, found) })}</p>}
            </div>
          </div>
        )}
        <div className="prep-run">
          <div className="prep-current">
            <div className="prep-stage">
              <b role="status" aria-live="polite">{cancelling ? t("prep.cancelling") : unknown ? t("prep.lastStage", { step: stage }) : stage}</b>
              {files && <small>{t("prep.files", files)}</small>}
              {nativeUnits && <>
                <small>{t("prep.nativeUnits", { done: nativeUnits.completed, total: nativeUnits.total })}</small>
                {nativeUnits.sourceBytesTotal > 0 && <small>{t("prep.nativeSourceBytes", {
                  done: size(t, nativeUnits.sourceBytesDone, i18n.language), total: size(t, nativeUnits.sourceBytesTotal, i18n.language),
                })}</small>}
                {nativeUnits.reused > 0 && <small>{t(nativeUnits.cacheVerified ? "prep.nativeCacheVerified" : "prep.nativeCacheAccepted", { count: nativeUnits.reused })}</small>}
              </>}
              {left !== null && !unknown && !cancelling && <small>{left < 60_000 ? t("prep.timeLeftShort") : t("prep.timeLeft", { count: Math.ceil(left / 60_000) })}</small>}
              {step?.batteryLow && !unknown && !cancelling && <small role="status">{t("prep.batteryLow")}</small>}
              {unknown && <small role="status">{t("prep.reconnecting")}</small>}
            </div>
            {elapsed !== null && <span className="prep-time">{t(clock?.native ? "prep.nativeElapsedTime" : clock?.observedOnly ? "prep.observedTime" : "prep.elapsedTime", { time: elapsedLabel(elapsed) })}</span>}
          </div>
          {progress !== null && fraction !== null && <div className="prep-total prep-local-progress" role="progressbar"
            aria-label={t("prep.stepProgress", { step: stage })} aria-valuemin={0} aria-valuemax={100} aria-valuenow={progress}>
            <Bar value={progress / 100} /><em>{progress} %</em>
          </div>}
          <ol className="prep-steps" aria-label={t("prep.possibleStages")}>
            {phaseSteps.map((p, i) => (
              <li key={p.id} className={i === phase ? "now" : ""} aria-current={i === phase ? "step" : undefined}>
                <i>{i + 1}</i><span><b>{t(`prep.phase.${p.id}`)}</b></span>
              </li>
            ))}
          </ol>
          <div className="prep-ft">
            {unknown && <Sk size="sm" icon="refresh" onClick={prep.refresh}>{t("prep.checkAgain")}</Sk>}
            <Sk size="sm" disabled={cancelling || prep.jobId === null} onClick={prep.cancel}>{t(cancelling ? "prep.cancelling" : "app.cancel")}</Sk>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="page prep" hidden={!visible}>
      {/* Saves already exist: the cartridge copy is gone (local folder erased…). */}
      <h2 className="prep-h">{t(state !== "needsCartridge" ? "prep.title" : returning ? "prep.missingTitle" : "prep.welcome")}</h2>
      {/* Once a version is installed, the cartridge asked for is the version shown's. */}
      {state === "needsCartridge" && game && asks && <p className="prep-for">{t("prep.forVersion", { game: gameName(t, game) })} <Region code={game.region} lang={cartridgeLanguages(game.languages)} /></p>}
      <p className="prep-sub">{state !== "needsCartridge" && !error && `${t("prep.notStarted")} `}{t(state !== "needsCartridge" ? "prep.wait" : returning ? "prep.missing" : android ? "prep.mobileIntro" : "prep.intro")}</p>
      {error && (
        <div className="prep-card err">
          <Icon name="info" />
          <div className="tx"><b>{t("prep.errorTitle")}</b><p>{errorText(error, t)}</p></div>
          {android || !onReport
            ? <Sk size="sm" icon="news" disabled={!onOpenLogs} onClick={onOpenLogs}>{t("logs.title")}</Sk>
            : <Sk size="sm" icon="bug" title={t("failedStart.reportHint")} onClick={() => onReport(error)}>{t("failedStart.report")}</Sk>}
        </div>
      )}
      {state === "needsCartridge" || android ? (
        <div className={`prep-drop${over ? " over" : ""}`} onClick={(e) => { if (!(e.target instanceof Element) || !e.target.closest("button")) choose(); }}>
          <Icon name="cart" />
          <div className="tx">
            <div className="prep-desktop-copy"><b>{t("prep.drop")}</b><p>{t("prep.dropText")}</p></div>
            <div className="prep-mobile-copy"><b>{t("prep.choose")}</b><p>{t("cartridges.detect")}</p></div>
          </div>
          <Sk size="lg" on icon="import" disabled={choosing} onClick={choose}>{t(choosing ? "prep.choosing" : "prep.choose")}</Sk>
        </div>
      ) : (
        <Act label={t(error ? "prep.retry" : "prep.start")} icon={error ? "refresh" : "ball"} onClick={() => start()} />
      )}
      {state === "needsCartridge" && !returning && cartridges.length > 0 && (
        <div className="prep-carts">
          {/* Closed at first: the essentials of the first run fit without scrolling. */}
          <button className="prep-carts-b" aria-expanded={showAccepted} aria-controls="prep-accepted" onClick={() => setShowAccepted((v) => !v)}>
            <LineIcon name={showAccepted ? "down" : "chev"} /> {t(showAccepted ? "prep.hideAccepted" : "prep.showAccepted")}
          </button>
          {showAccepted && <div id="prep-accepted">
            <Compatible games={cartridges} />
            <p>{t("cartridges.detect")}</p>
          </div>}
        </div>
      )}
      {state === "needsCartridge" && !returning && (
        <div className="prep-more">
          <p>{t(android ? "mobileFiles.oldInstall" : "prep.oldInstall")}</p>
          <Sk size="sm" icon="folder" disabled={android || importingInstall} onClick={onImportInstall}>{t(importingInstall ? "settings.importInstall.working" : "settings.importInstall.button")}</Sk>
        </div>
      )}
    </div>
  );
}
