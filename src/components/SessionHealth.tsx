import { useMemo, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { sessionHealth } from "../lib/sessionHealth";
import type { LogText } from "../data/source";

function Metric({ label, value, unknown }: { label: string; value: string | null; unknown: string }) {
  return <div className="health-metric"><dt>{label}</dt>
    <dd className={value === null ? "unknown" : ""} aria-label={value === null ? unknown : undefined} title={value === null ? unknown : undefined}>{value ?? "—"}</dd>
  </div>;
}

/** A local, read-only view of the actual selected log. It doesn't diagnose a
 * cause, invent a performance score, or infer missing end-of-session data. */
export function SessionHealth({ log, preview = false, children }: { log: LogText; preview?: boolean; children?: ReactNode }) {
  const { t, i18n } = useTranslation();
  const result = useMemo(() => sessionHealth(log.text, log.truncated), [log.text, log.truncated]);
  const { summary, audio, status } = result;
  const hasMetrics = !!(summary || audio);
  const number = (n: number | null | undefined, unit?: "second" | "millisecond") => n == null ? null : new Intl.NumberFormat(i18n.language, unit ? { style: "unit", unit, unitDisplay: "short" } : {}).format(n);
  const duration = summary ? [
    String(Math.floor(summary.durationSeconds / 3600)),
    String(Math.floor(summary.durationSeconds / 60) % 60).padStart(2, "0"),
    String(summary.durationSeconds % 60).padStart(2, "0"),
  ].join(":") : null;
  const unknown = t("logs.health.unknown");
  const metric = (label: string, value: string | null) => <Metric key={label} label={t(label)} value={value} unknown={unknown} />;
  return <section className="log-health" aria-label={t("logs.health.title")}>
    <header className="health-head">
      <h3><Icon name="heart" />{t("logs.health.title")}</h3>
      <span className={`health-state ${status}`}>{t(`logs.health.status.${status}`)}</span>
    </header>
    {preview && <p className="health-preview">{t("app.preview")}</p>}
    {hasMetrics ? <>
      <dl className="health-metrics">
        {metric("logs.health.duration", duration)}
        {metric("logs.health.frames", number(summary?.frames))}
        {metric("logs.health.saves", number(summary?.gameSaves))}
        {metric("logs.health.fpsDrops", number(summary?.fpsDropSeconds, "second"))}
        {metric("logs.health.underruns", number(audio?.underruns))}
        {metric("logs.health.silence", number(audio?.silenceMs, "millisecond"))}
      </dl>
      <details className="health-more">
        <summary><LineIcon name="chev" />{t("logs.health.details")}</summary>
        <dl className="health-metrics">
          {metric("logs.health.statesSaved", number(summary?.statesSaved))}
          {metric("logs.health.statesLoaded", number(summary?.statesLoaded))}
          {metric("logs.health.hangs", number(summary?.hangs))}
          {metric("logs.health.audioDropped", number(audio?.droppedFrames))}
          {metric("logs.health.audioEvents", number(audio?.deviceEvents))}
          {metric("logs.health.queueTarget", number(audio?.queueTargetMs, "millisecond"))}
        </dl>
      </details>
      <p className="health-note">{t("logs.health.note")}</p>
    </> : <p className="health-note">{t("logs.health.noSummary")}</p>}
    {children}
    {result.truncated && <p className="health-note truncated">{t("logs.health.truncated")}</p>}
  </section>;
}
