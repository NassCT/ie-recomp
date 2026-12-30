// The account's window (Solo side) and its button in the title bar. Neither shows without a server.
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../icons/Icon";
import { Sk } from "../ui";
import type { Game } from "../../data/types";
import { accountStatus, CLOUD_CHANGED, type AccountStatus } from "../../lib/cloud";
import { AccountPanel } from "./AccountPanel";
import { Portal } from "./parts";
import { useDialogFocus } from "../Dialogs";

export function AccountModal({
  status,
  game,
  onClose,
  onRefresh,
}: {
  status: AccountStatus;
  game: Game;
  onClose: () => void;
  onRefresh: () => void;
}) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  useDialogFocus(box, true);
  return (
    <Portal onClose={onClose}>
      <div ref={box} tabIndex={-1} className="vp modal confirm cloud-modal" role="dialog" aria-modal="true" aria-label={t("account.title")}>
        <div className="hd">
          <h2>{t("account.title")}</h2>
        </div>
        <div className="bd">
          <AccountPanel status={status} game={game} onRefresh={onRefresh} />
        </div>
        <div className="ft">
          <Sk size="lg" onClick={onClose}>
            {t("app.close")}
          </Sk>
        </div>
      </div>
    </Portal>
  );
}

export function AccountBadge({ game }: { game: Game }) {
  const { t } = useTranslation();
  const [status, setStatus] = useState<AccountStatus | null>(null);
  const [openAccount, setOpenAccount] = useState(false);

  const refreshTurn = useRef(0);
  const refresh = useCallback(() => {
    const turn = ++refreshTurn.current;
    accountStatus().then((st) => { if (turn === refreshTurn.current) { setStatus(st); if (!st.configured) setOpenAccount(false); } })
      .catch(() => { if (turn === refreshTurn.current) { setStatus(null); setOpenAccount(false); } });
  }, []);

  useEffect(() => {
    refresh();
    window.addEventListener(CLOUD_CHANGED, refresh);
    return () => { ++refreshTurn.current; window.removeEventListener(CLOUD_CHANGED, refresh); };
  }, [refresh]);

  if (!status?.configured) return null;

  return (
    <>
      <button
        className={`sk icb tbar-account${status.signedIn ? " signed" : ""}`}
        aria-label={t("account.title")}
        title={`${t("account.title")} · ${status.signedIn ? (status.profile?.email?.split("@")[0] || t("account.signedInShort")) : t("account.signInShort")}`}
        onClick={() => setOpenAccount(true)}
      >
        <Icon name="person" />
      </button>
      {openAccount && (
        <AccountModal status={status} game={game} onClose={() => setOpenAccount(false)} onRefresh={refresh} />
      )}
    </>
  );
}
