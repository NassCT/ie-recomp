import { launchLabel, type LaunchPhase } from "../lib/gameLaunch";
import { useTranslation } from "react-i18next";
import { Act, Empty, Sk } from "../components/ui";
import { DamagedSaves, QuickSavesOnly } from "../components/SaveFiles";
import { errorText } from "../lib/errors";
import { usePageKeys } from "../lib/nav";

/** No save: start a game, or import one (or put back a deleted one). */
export function NoSave({ running, playPhase, error, deleted, damaged, onRepair, quick, onQuick, onNew, onImport, onDeleted }: { damaged: number; onRepair: () => void; quick: number; onQuick: () => void; running: boolean; playPhase?: LaunchPhase; error: unknown; deleted: number; onNew: () => void; onImport: () => void; onDeleted: () => void }) {
  const { t } = useTranslation();
  usePageKeys({ a: onNew });
  return (
    <div className="page nosave">
      <Act label={t(launchLabel(playPhase, "home.newGame", running))} busy={running} onClick={onNew} />
      {error != null && <div className="play-error">{errorText(error, t)}</div>}
      <DamagedSaves count={damaged} running={running} onRepair={onRepair} />
      <QuickSavesOnly count={quick} onOpen={onQuick} />
      <Empty icon="save" title={t("empty.savesTitle")} text={t("empty.saves")}
        action={<div className="empty-actions">
          <Sk size="sm" icon="import" onClick={onImport}>{t("saves.import")}</Sk>
          {deleted > 0 && <Sk size="sm" icon="refresh" onClick={onDeleted}>{t("saves.deletedButton", { count: deleted })}</Sk>}
        </div>} />
    </div>
  );
}
