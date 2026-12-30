import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { readLog, type LogFile, type LogText } from "../data/source";
import { errorText } from "../lib/errors";
import { comparableLogs, recordedResolution, sessionHealth, sessionRates } from "../lib/sessionHealth";
import { LineIcon } from "../icons/Icon";

/** The current session and one explicitly chosen, distinct log from the same
 * edition. No logs, metrics or settings are uploaded or retained by this view. */
export function SessionComparison({ selected, log, files }: { selected: LogFile; log: LogText; files: LogFile[] }) {
  const { t, i18n } = useTranslation();
  const candidates = comparableLogs(selected, files);
  const [other, setOther] = useState("");
  const [result, setResult] = useState<{ name: string; log?: LogText; error?: string }>();
  const chosen = candidates.find(file => file.name === other);
  const current = chosen && result?.name === chosen.name ? result : undefined;
  useEffect(() => {
    if (!chosen) return;
    const { name, game } = chosen;
    let alive = true;
    void readLog(name, game).then(log => { if (alive) setResult({ name, log }); })
      .catch(error => { if (alive) setResult({ name, error: errorText(error, t) }); });
    return () => { alive = false; };
  }, [chosen?.name, chosen?.game, t]);
  const first = useMemo(() => sessionHealth(log.text, log.truncated), [log.text, log.truncated]);
  const second = useMemo(() => current?.log ? sessionHealth(current.log.text, current.log.truncated) : null, [current?.log]);
  const scaleA = useMemo(() => first.summary ? recordedResolution(log.text) : null, [first, log.text]);
  const scaleB = useMemo(() => second?.summary && current?.log ? recordedResolution(current.log.text) : null, [second, current?.log]);
  if (!candidates.length) return null;
  const date = (file: LogFile) => new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "medium" }).format(new Date(file.modified));
  const count = (n: number | null, unit?: "second" | "millisecond") => n == null ? "—" : new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 2, ...(unit ? { style: "unit", unit, unitDisplay: "short" } : {}) }).format(n);
  const scale = (value: ReturnType<typeof recordedResolution>) => {
    return value ? `×${value.scale}${value.autoObserved ? ` · ${t("logs.compare.autoObserved")}` : ""}` : "—";
  };
  const a = sessionRates(first), b = second && sessionRates(second);
  const rows = b ? [
    [t("logs.health.duration"), count(a.duration, "second"), count(b.duration, "second")],
    [t("logs.compare.degraded"), count(a.fpsDrops, "second"), count(b.fpsDrops, "second")],
    [t("logs.health.underruns"), count(a.underruns), count(b.underruns)],
    [t("logs.compare.underrunsMinute"), count(a.underrunsPerMinute), count(b.underrunsPerMinute)],
    [t("logs.health.silence"), count(a.silenceMs, "millisecond"), count(b.silenceMs, "millisecond")],
    [t("logs.compare.scale"), scale(scaleA), scale(scaleB)],
  ] : [];
  return <details className="health-more health-compare">
    <summary><LineIcon name="chev" />{t("logs.compare.title")}</summary>
    <label className="health-compare-picker">{t("logs.compare.choose")}<select value={chosen?.name ?? ""} onChange={event => { setResult(undefined); setOther(event.target.value); }}>
      <option value="">{t("logs.compare.choose")}</option>
      {candidates.map(file => <option key={file.name} value={file.name}>{date(file)} · {file.name}</option>)}
    </select></label>
    {chosen && !current && <p role="status" className="health-note">{t("logs.health.loading")}</p>}
    {current?.error && <p role="alert" className="log-read-error">{current.error}</p>}
    {chosen && second && <>
      <table className="health-compare-table"><caption>{t("logs.compare.updated")}</caption>
        <thead><tr><th scope="col">{t("logs.compare.measure")}</th><th scope="col">A · {date(selected)}</th><th scope="col">B · {date(chosen)}</th></tr></thead>
        <tbody><tr><th scope="row">{t("logs.compare.status")}</th><td>{t(`logs.health.status.${first.status}`)}</td><td>{t(`logs.health.status.${second.status}`)}</td></tr>
          {rows.map(([label, av, bv]) => <tr key={label}><th scope="row">{label}</th><td>{av}</td><td>{bv}</td></tr>)}</tbody>
      </table>
      {(first.truncated || second.truncated) && <p className="health-note truncated">{t("logs.health.truncated")}</p>}
      <p className="health-note">{t("logs.compare.note")}</p>
    </>}
  </details>;
}
