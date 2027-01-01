import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type HTMLAttributes, type KeyboardEvent, type MouseEvent, type PointerEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { PageTitle, Empty, Region, Sk } from "../components/ui";
import { Confirm, useDialogFocus, type Note } from "../components/Dialogs";
import { LineIcon } from "../icons/Icon";
import { PrivateFolder } from "../components/PrivateFolder";
import { isMobileLayout, isAndroidLauncher } from "../lib/mobile";
import { Art } from "../lib/art";
import { ago, cartridgeLanguages, cartridgeLanguagesCompact, cssUrl } from "../lib/format";
import { useThumbnail } from "../lib/thumbnail";
import { errorText } from "../lib/errors";
import { useModalClose, usePageKeys } from "../lib/nav";
import { codeLabel, copyShot, deleteShot, gameName, gameOfCode, knownCodes, loadDeletedShots, openFolder, restoreShot, shotVersion } from "../data/source";
import type { Shot } from "../data/types";
import { anchoredZoom, clampPercent, FIT_VIEW, GalleryGesture, MAX_ZOOM, stepZoom, type GalleryView, type GalleryPoint, type GallerySize } from "../lib/galleryGestures";
export { clampPercent } from "../lib/galleryGestures";

/** Wraps screenshot navigation smoothly across the current filtered list. */
export function nextShotIndex(current: number, step: 1 | -1, total: number): number {
  if (total <= 0) return -1;
  const base = current >= 0 && current < total ? current : 0;
  return (base + step + total) % total;
}

/** Toggles lightbox magnification between fit (1×) and detail zoom (2×). */
export function toggleZoomLevel(current: number): number {
  return current > 1 ? 1 : 2;
}

/** A screenshot as a picture: the real file (a small copy of it in a list), or an illustration in the browser's examples. */
function Picture({ shot, className, children, elemRef, style, small, ...rest }: {
  shot: Shot; className: string; children?: ReactNode; elemRef?: (el: HTMLElement | null) => void; small?: boolean;
} & HTMLAttributes<HTMLElement>) {
  const { element, url } = useThumbnail(small ? shot.src : undefined);
  const src = small ? url : shot.src;
  return shot.src
    ? <i ref={(el) => { element.current = el; elemRef?.(el); }} className={`${className} real`} style={{ ...style, backgroundImage: src && cssUrl(src) }} {...rest}>{children}</i>
    : <span ref={elemRef} className="shot-art-wrap" style={{ display: "contents" }}><Art id={shot.art ?? ""} className={className} style={style} {...rest}>{children}</Art></span>;
}

/** The screenshots taken in game (F12), most recent first. They are not tied to any save; their
 *  name gives the version, which filters them. A double click (or A) shows one large, where left
 *  and right (LB / RB) go to the previous and next; Space (X) copies it to the clipboard, Delete
 *  (Y) sets it aside after a confirmation. The deleted ones can be put back. */
export function Gallery({ gameCode, shots, phase, onChanged, onNote }: {
  gameCode: string; shots: Shot[]; phase: "loading" | "ready" | "unknown"; onChanged: () => void; onNote: (n: Note) => void;
}) {
  const { t, i18n } = useTranslation();
  const android = isAndroidLauncher();
  const lightboxTitleId = useId();
  const binTitleId = useId();
  const [filter, setFilter] = useState("all");
  const versionOf = useCallback((s: Shot) => shotVersion(s.id) ?? "other", []);
  // The versions in the order of the game menu; "other": a picture whose name says no version.
  const versions = useMemo(
    () => [...knownCodes(), "other"].filter((v) => shots.some((s) => versionOf(s) === v)),
    [shots, versionOf],
  );
  const shown = useMemo(
    () => (filter === "all" ? shots : shots.filter((s) => versionOf(s) === filter)),
    [filter, shots, versionOf],
  );
  const [sel, setSel] = useState(shown[0]?.id);
  const [large, setLarge] = useState(false);
  const [view, setView] = useState<GalleryView>({ ...FIT_VIEW });
  const viewRef = useRef(view);
  const zoom = view.zoom;
  const [touching, setTouching] = useState(false);
  const updateView = useCallback((next: GalleryView) => {
    // Pointer moves may arrive between React renders. Keep the actual transform
    // synchronous so the next finger starts from what was really applied.
    viewRef.current = next;
    setView(next);
  }, []);
  // Freeze the file the player confirmed, not whatever is selected when
  // a read or a later keypress updates the visible grid.
  const [asking, setAsking] = useState<Shot | null>(null);
  const [deleted, setDeleted] = useState<Shot[] | null>(null);
  const [binPhase, setBinPhase] = useState<"loading" | "ready" | "unknown">("loading");
  const [binOpen, setBinOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const mounted = useRef(false);
  const binReads = useRef(0);
  const disabled = phase !== "ready" || busy;
  const phaseRef = useRef(phase);
  phaseRef.current = phase;
  const gridRef = useRef<HTMLDivElement>(null);
  const filtersRef = useRef<HTMLDivElement>(null);
  const lightboxRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);
  const binRef = useRef<HTMLDivElement>(null);
  const wasLargeRef = useRef(false);
  const shotElsRef = useRef<Map<string, HTMLElement>>(new Map());
  const gesture = useRef(new GalleryGesture());
  const suppressTouchClick = useRef(false);

  const readBin = useCallback(async () => {
    const turn = ++binReads.current;
    setBinPhase("loading");
    try {
      const items = await loadDeletedShots(gameCode);
      if (mounted.current && turn === binReads.current) { setDeleted(items); setBinPhase("ready"); }
    } catch {
      if (mounted.current && turn === binReads.current) setBinPhase("unknown");
    }
  }, [gameCode]);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; binReads.current++; };
  }, []);
  useEffect(() => {
    if (phase === "ready") void readBin();
    else { binReads.current++; setBinPhase("unknown"); }
  }, [gameCode, phase, readBin]);
  useEffect(() => { if (gridRef.current) gridRef.current.scrollTop = 0; }, [filter]);

  const shot = shown.find((s) => s.id === sel) ?? shown[0];
  const at = shot ? shown.indexOf(shot) : -1;

  // Reset zoom and pan whenever switching screenshots or closing the lightbox.
  useLayoutEffect(() => {
    gesture.current.reset();
    setTouching(false);
    updateView({ ...FIT_VIEW });
  }, [shot?.id, large, updateView]);
  useEffect(() => {
    if (asking) { gesture.current.reset(); setTouching(false); }
  }, [asking]);

  // Return keyboard focus cleanly to the active thumbnail (including after navigating Left/Right) on close.
  useEffect(() => {
    if (wasLargeRef.current && !large) {
      const target = (shot ? shotElsRef.current.get(shot.id) : undefined)
        ?? gridRef.current?.querySelector<HTMLElement>(".shot.on, .shot");
      if (target) {
        if (typeof target.scrollIntoView === "function") target.scrollIntoView({ block: "nearest" });
        target.focus({ preventScroll: true });
      }
    }
    wasLargeRef.current = large;
  }, [large, shot]);

  const timeFmt = useMemo(
    () => new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit" }),
    [i18n.language],
  );
  const time = useCallback((iso: string) => `${ago(t, iso, i18n.language)} · ${timeFmt.format(new Date(iso))}`, [t, i18n.language, timeFmt]);
  const versionName = useCallback((v: string) => (v === "other" ? t("gallery.other") : codeLabel(t, v)), [t]);
  // A filter's name: the version's, with its region and language badge.
  const versionChip = (v: string) => {
    const g = gameOfCode(v);
    if (!g) return versionName(v);
    const title = [t(`regions.${g.region}`, { defaultValue: g.region }), cartridgeLanguages(g.languages)].filter(Boolean).join(" · ");
    return <>{gameName(t, g)} <Region code={g.region} title={title} lang={cartridgeLanguagesCompact(g.languages)} /></>;
  };

  const go = useCallback((step: 1 | -1) => setSel((cur) => {
    if (!shown.length) return cur;
    const i = shown.findIndex((s) => s.id === cur);
    const next = nextShotIndex(i, step, shown.length);
    return next >= 0 ? shown[next].id : cur;
  }), [shown]);

  const position = (e: { clientX: number; clientY: number; currentTarget: HTMLElement }): { point: GalleryPoint; size: GallerySize } => {
    const r = e.currentTarget.getBoundingClientRect();
    return { point: { x: e.clientX - r.left, y: e.clientY - r.top }, size: { width: r.width, height: r.height } };
  };
  const stopGesture = () => { gesture.current.reset(); setTouching(false); };
  const toggleZoom = (e?: MouseEvent<HTMLElement>) => {
    stopGesture();
    const current = viewRef.current;
    const next = toggleZoomLevel(current.zoom);
    const anchor = e ? position(e) : { point: { x: 50, y: 50 }, size: { width: 100, height: 100 } };
    updateView(anchoredZoom(current, next, anchor.point, anchor.point, anchor.size));
  };
  const adjustZoom = (delta: number) => {
    stopGesture();
    updateView(stepZoom(viewRef.current, delta));
  };
  const resetZoom = () => { stopGesture(); updateView({ ...FIT_VIEW }); };

  const onStagePointer = (e: PointerEvent<HTMLDivElement>) => {
    if (e.pointerType !== "touch") { suppressTouchClick.current = false; return; }
    suppressTouchClick.current = true;
    const { point, size } = position(e);
    gesture.current.down(e.pointerId, point, viewRef.current, size);
    setTouching(gesture.current.active);
    // Keep a horizontal swipe/pinch coherent if a finger leaves the image.
    // touch-action still lets the browser cancel a vertical scroll at fit.
    try { e.currentTarget.setPointerCapture(e.pointerId); } catch { /* implicit capture is sufficient */ }
  };
  const onStageMove = (e: PointerEvent<HTMLDivElement>) => {
    const { point, size } = position(e);
    if (e.pointerType === "touch") {
      const result = gesture.current.move(e.pointerId, point, size);
      if (result.view) updateView(result.view);
      return;
    }
    // Preserve the established desktop pointer-to-pan behavior while zoomed.
    const current = viewRef.current;
    if (current.zoom > 1 && size.width > 0 && size.height > 0) updateView({ zoom: current.zoom,
      x: clampPercent(point.x / size.width * 100), y: clampPercent(point.y / size.height * 100) });
  };
  const onStageUp = (e: PointerEvent<HTMLDivElement>) => {
    if (e.pointerType !== "touch") return;
    const { point, size } = position(e);
    const result = gesture.current.up(e.pointerId, point, viewRef.current, size);
    setTouching(gesture.current.active);
    if (result.view) updateView(result.view);
    if (result.swipe && shown.length > 1) go(result.swipe);
    else if (result.tap) {
      const current = viewRef.current;
      updateView(anchoredZoom(current, toggleZoomLevel(current.zoom), result.tap, result.tap, size));
    }
  };
  const onStageCancel = (e: PointerEvent<HTMLDivElement>) => {
    if (e.pointerType !== "touch") return;
    gesture.current.cancel(e.pointerId);
    setTouching(gesture.current.active);
  };
  const onStageClick = (e: MouseEvent<HTMLDivElement>) => {
    const native = e.nativeEvent as { pointerType?: string; sourceCapabilities?: { firesTouchEvents?: boolean } };
    if (suppressTouchClick.current || native.pointerType === "touch" || native.sourceCapabilities?.firesTouchEvents) {
      // Touch taps were handled on pointerup. Never turn a swipe, canceled
      // scroll, pinch or pointer-capture synthetic click into a second zoom.
      suppressTouchClick.current = false;
      return;
    }
    toggleZoom(e);
  };

  const fail = (e: unknown) => { if (mounted.current) onNote({ text: errorText(e, t), error: true }); };
  const stamp = (s: Shot) => s.modified ?? Date.parse(s.taken);
  const begin = () => {
    if (!mounted.current || phaseRef.current !== "ready" || busyRef.current) return false;
    busyRef.current = true; setBusy(true); return true;
  };
  const finish = () => { busyRef.current = false; if (mounted.current) setBusy(false); };
  const askDelete = () => {
    if (shot && phaseRef.current === "ready" && !busyRef.current) setAsking(shot);
  };
  const copy = () => {
    const target = shot;
    if (!target || !begin()) return;
    copyShot(target.id, gameCode, stamp(target))
      .then(() => { if (mounted.current) onNote({ text: t(android ? "mobileFiles.shareOpened" : "gallery.copied") }); })
      .catch(fail).finally(finish);
  };

  useModalClose(() => setLarge(false), large && !asking);
  useModalClose(() => setBinOpen(false), binOpen);
  useDialogFocus(lightboxRef, large && !asking, { initialFocus: closeBtnRef, returnFocus: false });
  useDialogFocus(binRef, binOpen);

  usePageKeys(binOpen ? { back: () => { setBinOpen(false); return true; } } : shot ? {
    a: () => setLarge(true),
    x: copy,
    y: askDelete,
    back: () => { if (!large && !asking) return false; if (asking) setAsking(null); else setLarge(false); return true; },
    side: (step) => { if (!large || asking) return false; go(step); return true; },
  } : {});

  const onLightboxKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (asking || !shown.length) return;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      e.stopPropagation();
      if (shown.length > 1) go(e.key === "ArrowLeft" ? -1 : 1);
    } else if (e.key === "Home") {
      e.preventDefault();
      e.stopPropagation();
      setSel(shown[0].id);
    } else if (e.key === "End") {
      e.preventDefault();
      e.stopPropagation();
      setSel(shown[shown.length - 1].id);
    } else if (e.key === "+" || e.key === "=" || e.key.toLowerCase() === "z") {
      e.preventDefault();
      toggleZoom();
    } else if (e.key === "-" || e.key === "0") {
      e.preventDefault();
      resetZoom();
    }
  };

  const zoomFormat = useMemo(() => new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 2 }), [i18n.language]);
  const zoomLabel = zoomFormat.format(zoom);

  const filterKeys = useMemo(() => ["all", ...versions], [versions]);
  const onFiltersKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight" && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    e.stopPropagation();
    const cur = filterKeys.indexOf(filter);
    const nextIdx = e.key === "Home" ? 0
      : e.key === "End" ? filterKeys.length - 1
      : (cur + (e.key === "ArrowRight" ? 1 : -1) + filterKeys.length) % filterKeys.length;
    setFilter(filterKeys[nextIdx]);
    filtersRef.current?.querySelectorAll<HTMLButtonElement>("button")[nextIdx]?.focus();
  };

  const remove = () => {
    const target = asking;
    setAsking(null);
    if (!target || !begin()) return;
    const targetAt = shown.findIndex((s) => s.id === target.id);
    // Keep the large view on the next picture only after a successful move.
    const next = shown[targetAt + 1] ?? shown[targetAt - 1];
    deleteShot(target.id, gameCode, stamp(target)).then(() => {
      if (!mounted.current) return;
      if (!next) setLarge(false);
      setSel(next?.id);
      onNote({ text: t("gallery.deleted") });
      onChanged(); void readBin();
    }).catch(fail).finally(finish);
  };
  const restore = (s: Shot) => {
    if (binPhase !== "ready" || !begin()) return;
    restoreShot(s.id, gameCode, stamp(s)).then((id) => {
      if (!mounted.current) return;
      setSel(id);
      onNote({ text: t("gallery.restored") });
      onChanged(); void readBin();
    }).catch(fail).finally(finish);
  };

  const registerShotEl = (id: string, el: HTMLElement | null) => {
    const node = el?.classList.contains("shot-art-wrap") ? (el.firstElementChild as HTMLElement | null) : el;
    if (node) shotElsRef.current.set(id, node);
    else shotElsRef.current.delete(id);
  };

  return (
    <>
      <PageTitle title={t("gallery.title")}>{phase === "ready" ? t("gallery.count", { count: shots.length }) : t(phase === "loading" ? "gallery.loading" : "gallery.unverified")}</PageTitle>
      <div className="tools">
        {shot && <Sk size="sm" icon={android ? "export" : "copy"} disabled={disabled} onClick={copy}>{t(android ? "mobileFiles.share" : "gallery.copy")}</Sk>}
        {shot && <Sk size="sm" icon="trash" disabled={disabled} onClick={askDelete}>{t("gallery.delete")}</Sk>}
        {!!deleted?.length && <Sk size="sm" icon="refresh" disabled={disabled} onClick={() => setBinOpen(true)}>{t("gallery.deletedButton", { count: deleted.length })}</Sk>}
        {phase === "ready" && binPhase === "unknown" && <Sk size="sm" icon="refresh" onClick={() => void readBin()}>{t("gallery.retryDeleted")}</Sk>}
        {phase === "unknown" && <Sk size="sm" icon="refresh" onClick={onChanged}>{t("gallery.retry")}</Sk>}
        <PrivateFolder label={t("gallery.folder")} onOpen={() => void openFolder("shots")} alternative="share" />
      </div>
      {shots.length === 0 ? (
        <div className="page">{phase === "ready" ? <Empty icon="image" title={t("empty.shotsTitle")} text={t("empty.shots")} />
          : <p className="note" role="status">{t(phase === "loading" ? "gallery.loading" : "gallery.unverified")}</p>}</div>
      ) : (<>
        {versions.length > 1 && (
          <div ref={filtersRef} className="gallery-filters" role="tablist" aria-label={t("hints.filter")} onKeyDown={onFiltersKeyDown}>
            <Sk role="tab" size="sm" on={filter === "all"} onClick={() => setFilter("all")}>{t("gallery.all")} <em>{shots.length}</em></Sk>
            {versions.map((v) => <Sk key={v} role="tab" size="sm" on={filter === v} onClick={() => setFilter(v)}>{versionChip(v)} <em>{shots.filter((s) => versionOf(s) === v).length}</em></Sk>)}
          </div>
        )}
        <div ref={gridRef} className={`page gallery${versions.length > 1 ? " filtered" : ""}`}>
          {shown.map((s) => {
            const v = versionOf(s);
            const g = gameOfCode(v);
            const chip = filter === "all" && versions.length > 1 && g ? `${gameName(t, g)} · ${g.region}` : "";
            return (
              <Picture key={s.id} shot={s} small elemRef={(el) => registerShotEl(s.id, el)}
                className={`shot${s.id === shot?.id ? " on" : ""}`} role="button" tabIndex={0}
                aria-pressed={s.id === shot?.id}
                onClick={() => { setSel(s.id); if (isMobileLayout()) setLarge(true); }} onFocus={() => setSel(s.id)}
                onDoubleClick={() => { setSel(s.id); setLarge(true); }}
                onKeyDown={(e) => {
                  if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); setSel(s.id); setLarge(true); }
                }}>
                {chip && <em className="shot-ver">{chip}</em>}
                <span>{time(s.taken)}</span>
                {/* Its name is the text shown on it (WCAG 2.5.3, label in name), then the version. */}
                {!chip && <span className="sr-only"> · {versionName(v)}</span>}
              </Picture>
            );
          })}
        </div>
      </>)}
      {large && shot && <>
        <div className="veil" onClick={() => setLarge(false)} />
        <div ref={lightboxRef} tabIndex={-1} className="vp modal shot-view" role="dialog" aria-modal="true" aria-labelledby={lightboxTitleId} onKeyDown={onLightboxKeyDown}>
          <div className="hd">
            <h2 id={lightboxTitleId}>{t("gallery.title")}</h2>
            <span className="shot-hd-meta">
              {versions.length > 1 && <span className="shot-hd-ver">{versionChip(versionOf(shot))}</span>}
              <span>{time(shot.taken)}</span>
              <em className="shot-pos">{at + 1} / {shown.length}</em>
            </span>
            <div className="shot-zoom-controls" role="group" aria-label={t("gallery.zoom")}>
              <button type="button" className="sk sm shot-zoom-step" title={t("gallery.zoomOut")} aria-label={t("gallery.zoomOut")} disabled={zoom <= 1} onClick={() => adjustZoom(-0.5)}>−</button>
              <button type="button" className={`sk sm shot-zoom${zoom > 1 ? " on" : ""}`} title={t(zoom > 1 ? "gallery.zoomFit" : "gallery.zoomIn")} aria-label={`${t(zoom > 1 ? "gallery.zoomFit" : "gallery.zoomIn")} (×${zoomLabel})`} onClick={() => toggleZoom()}>×{zoomLabel}</button>
              <button type="button" className="sk sm shot-zoom-step" title={t("gallery.zoomIn")} aria-label={t("gallery.zoomIn")} disabled={zoom >= MAX_ZOOM} onClick={() => adjustZoom(0.5)}>+</button>
            </div>
            <button ref={closeBtnRef} type="button" className="sk icb" title={t("app.close")} aria-label={t("app.close")} onClick={() => setLarge(false)}><LineIcon name="x" /></button>
          </div>
          <div className="shot-stage">
            <div className={`shot-viewport${zoom > 1 ? " zoomed" : ""}${touching ? " is-gesturing" : ""}`} onClick={onStageClick}
              onPointerDown={onStagePointer} onPointerMove={onStageMove} onPointerUp={onStageUp} onPointerCancel={onStageCancel} onLostPointerCapture={onStageCancel}>
              <Picture shot={shot} className={`shot-big${zoom > 1 ? " zoomed" : ""}`}
                style={{ transform: zoom > 1 ? `scale(${zoom})` : undefined, transformOrigin: `${view.x}% ${view.y}%` }} />
            </div>
            {shown.length > 1 && <>
              <button type="button" className="sk icb shot-prev" title={t("gallery.previous")} aria-label={t("gallery.previous")} onClick={() => go(-1)}><LineIcon name="chev" /></button>
              <button type="button" className="sk icb shot-next" title={t("gallery.next")} aria-label={t("gallery.next")} onClick={() => go(1)}><LineIcon name="chev" /></button>
            </>}
          </div>
          <div className="ft shot-ft">
            <Sk size="lg" icon={android ? "export" : "copy"} disabled={disabled} onClick={copy}>{t(android ? "mobileFiles.share" : "gallery.copy")}</Sk>
            <Sk size="lg" red icon="trash" disabled={disabled} onClick={askDelete}>{t("gallery.delete")}</Sk>
            <div className="push shot-meta">
              <span className="shot-file" title={shot.id}>{shot.id}</span>
              <span className="shot-keys">{t("gallery.keys")}</span>
              <span className="shot-touch-hint">{t(zoom > 1 ? "gallery.touchPanHint" : shown.length > 1 ? "gallery.touchHint" : "gallery.touchZoomHint")}</span>
            </div>
          </div>
        </div>
      </>}
      {asking && <>
        <div className="veil" onClick={() => setAsking(null)} />
        <Confirm danger title={t("gallery.deleteTitle")} text={`${t("gallery.deleteText")} ${asking.id}`} ok={t("gallery.delete")} onOk={remove} onCancel={() => setAsking(null)} />
      </>}
      {binOpen && <>
        <div className="veil" onClick={() => setBinOpen(false)} />
        <div ref={binRef} tabIndex={-1} className="vp modal confirm backups" role="dialog" aria-modal="true" aria-labelledby={binTitleId}>
          <div className="hd"><h2 id={binTitleId}>{t("gallery.deletedTitle")}</h2></div>
          <div className="bd">
            {binPhase !== "ready" && <p role="status">{t(binPhase === "loading" ? "gallery.loading" : "gallery.unverified")} {binPhase === "unknown" && <Sk size="sm" disabled={disabled} onClick={() => void readBin()}>{t("gallery.retry")}</Sk>}</p>}
            {!deleted?.length ? (binPhase === "ready" && <p>{t("gallery.deletedNone")}</p>) : (
              <div className="blist">
                {deleted.map((s) => (
                  <div key={s.id} className="brow">
                    <Picture shot={s} small className="bthumb" />
                    <div className="tx"><b>{shotVersion(s.id) ? versionName(versionOf(s)) : s.id}</b><small>{time(s.taken)}</small></div>
                    <Sk size="sm" icon="refresh" disabled={disabled || binPhase !== "ready"} onClick={() => restore(s)}>{t("saves.restore")}</Sk>
                  </div>
                ))}
              </div>
            )}
            <p className="hint">{t("gallery.deletedHint")}</p>
          </div>
          <div className="ft"><Sk size="lg" onClick={() => setBinOpen(false)}>{t("app.close")}</Sk></div>
        </div>
      </>}
    </>
  );
}
