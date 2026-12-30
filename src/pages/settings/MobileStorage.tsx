import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "../../components/ui";
import { mobileStorageSnapshot, type MobileStorageSnapshot } from "../../data/source";
import { size } from "../../lib/format";
import { Group } from "./rows";

export function MobileStorage() {
  const { t, i18n } = useTranslation();
  const [snapshot, setSnapshot] = useState<MobileStorageSnapshot | null>(null);
  const [request, setRequest] = useState(0);
  const [busy, setBusy] = useState(true);
  useEffect(() => {
    let alive = true;
    mobileStorageSnapshot().then((result) => {
      if (alive) setSnapshot(result);
    }).catch(() => {
      if (alive) setSnapshot(null);
    }).finally(() => {
      if (alive) setBusy(false);
    });
    return () => { alive = false; };
  }, [request]);
  const refresh = () => {
    setBusy(true);
    setSnapshot(null);
    setRequest((n) => n + 1);
  };
  const display = (bytes: number) => bytes < 1024
    ? t("mobileStorage.bytes", { n: new Intl.NumberFormat(i18n.language).format(bytes) })
    : size(t, bytes, i18n.language);
  return (
    <>
      <Group>{t("mobileStorage.group")}</Group>
      <div className="opt">
        <div className="tx">
          <b>{t("mobileStorage.free")}</b>
          <small role="status">{busy ? t("mobileStorage.reading") : snapshot?.freeBytes == null
            ? t("mobileStorage.unavailable") : display(snapshot.freeBytes)}</small>
        </div>
        <Sk size="sm" disabled={busy} onClick={refresh}>{t("mobileStorage.refresh")}</Sk>
      </div>
      {snapshot && !busy && <>
        <p className="opt-note">{t("mobileStorage.description")}</p>
        {snapshot.categories.map((row) => <div className="opt" key={row.id}>
          <div className="tx"><b>{t(`mobileStorage.categories.${row.id}`)}</b>
            {row.partial && <small>{t("mobileStorage.incomplete")}</small>}
          </div>
          <b>{row.partial ? t("mobileStorage.atLeast", { size: display(row.bytes) }) : display(row.bytes)}</b>
        </div>)}
        <p className="opt-note">{t("mobileStorage.hint")}</p>
      </>}
    </>
  );
}
