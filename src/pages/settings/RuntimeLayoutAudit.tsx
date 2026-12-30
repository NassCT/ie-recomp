import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "../../components/ui";
import { auditRuntimeLayout, type RuntimeAudit } from "../../data/source";
import { size } from "../../lib/format";
import { Opt } from "./rows";

/** An explicit, read-only check. No file names or arbitrary file contents are
 * returned, and even byte-identical originals are never cleanup candidates. */
export function RuntimeLayoutAudit() {
  const { t, i18n } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [attempted, setAttempted] = useState(false);
  const [audit, setAudit] = useState<RuntimeAudit | null>(null);
  const check = () => {
    setBusy(true);
    setAttempted(true);
    setAudit(null);
    auditRuntimeLayout().then(setAudit).catch(() => setAudit(null)).finally(() => setBusy(false));
  };
  return (
    <Opt k="layoutAudit" wide>
      <div className="seg"><Sk size="sm" disabled={busy} onClick={check}>{t(busy ? "settings.layoutAudit.reading" : "settings.layoutAudit.scan")}</Sk></div>
      {attempted && !busy && <div role="status" className="opt-note">
        {!audit ? t("settings.layoutAudit.unavailable") : <>
          <p>{t(audit.layout === "flat" ? "settings.layoutAudit.flat" : "settings.layoutAudit.grouped")}</p>
          {!audit.gameFolderPresent && <p>{t("settings.layoutAudit.gameMissing")}</p>}
          {audit.roots.map(row => <div key={row.role}>
            <b>{t(`settings.layoutAudit.roles.${row.role}`)}</b>
            {row.absent ? <p>{t("settings.layoutAudit.absent")}</p> : <>
              <p>{t(row.active ? "settings.layoutAudit.active" : "settings.layoutAudit.retained", { n: row.known, size: size(t, row.bytes, i18n.language) })}</p>
              {!row.active && row.known > 0 && <p>{t("settings.layoutAudit.comparison", { matching: row.matching, different: row.different, missing: row.missingCopy, unchecked: row.unchecked })}</p>}
              {row.other > 0 && <p>{t("settings.layoutAudit.other", { n: row.other })}</p>}
              {row.partial && <p>{t("settings.layoutAudit.partial")}</p>}
            </>}
          </div>)}
          <p>{t("settings.layoutAudit.keep")}</p>
        </>}
      </div>}
    </Opt>
  );
}
