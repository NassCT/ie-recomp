// The IE Recomp account: sign-in, legal documents, profile, sanctions, devices, deletion. Nothing is
// asked of the network unless a server is configured (IE_SERVER_URL).
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../../icons/Icon";
import { More, Sk, Tag } from "../ui";
import type { Game } from "../../data/types";
import { formatDate } from "../../lib/format";
import { accountCancelSignIn, accountDelete, accountDevices, accountRemoveDevice, accountSanctions, accountSignIn, cloudErrorText, cloudGroupForGame, cloudOverview, cloudPull, type AccountSanction, type AccountStatus, type CloudGroup, type CloudOverview, type DeviceInfo, type SignInProvider } from "../../lib/cloud";
import { LegalDocuments } from "./LegalNotices";
import { Card, Said } from "./parts";
import { Profile } from "./Profile";
import { Sanctions } from "./Sanctions";
import { useMounted, useRequest, type Request } from "./useRequest";

/** The way in: the browser opens on Discord, Google or the e-mail form. */
function SignIn({ online, req, onRefresh }: { online?: boolean; req: Request; onRefresh: () => void }) {
  const { t, i18n } = useTranslation();
  const cancelled = useRef(false);
  const signIn = (provider: SignInProvider) => req.run(async () => {
    cancelled.current = false;
    const said = (k: string) => t(`account.browserPage.${k}`);
    const page = { lang: i18n.language, doneTitle: said("doneTitle"), doneText: said("doneText"), failedTitle: said("failedTitle"), failedText: said("failedText") };
    try { await accountSignIn(provider, page); } catch (e) { if (cancelled.current) return; throw e; }
    onRefresh();
    return t("account.signedInNotice");
  });
  return (
    <Card title={t(online ? "multi.signIn.title" : "account.signInTitle")}>
      <p>{t(online ? "multi.signIn.desc" : "account.signInDesc")}</p>
      {/* While the browser is open: one thing to know, one way out. */}
      {req.busy ? (
        <div className="card-actions" role="status">
          <span>{t("account.browserWaiting")}</span>
          <Sk size="sm" onClick={() => { cancelled.current = true; void accountCancelSignIn(); }}>{t("app.cancel")}</Sk>
        </div>
      ) : (
        <div className="card-actions">
          <Sk size="sm" icon="discord" onClick={() => void signIn("discord")}>{t("account.signInDiscord")}</Sk>
          <Sk size="sm" icon="globe" onClick={() => void signIn("google")}>{t("account.signInGoogle")}</Sk>
          <Sk size="sm" icon="lock" onClick={() => void signIn("password")}>{t("account.signInEmail")}</Sk>
        </div>
      )}
    </Card>
  );
}

/** The saves of the game played that are only in the cloud. */
function CloudOnly({ group, req }: { group: CloudGroup; req: Request }) {
  const { t, i18n } = useTranslation();
  const mounted = useMounted();
  const [overview, setOverview] = useState<CloudOverview | null>(null);
  const load = useCallback(() => { cloudOverview(group).then((o) => { if (mounted.current) setOverview(o); }).catch(() => {}); }, [group, mounted]);
  useEffect(load, [load]);
  const saves = overview?.saves.filter((s) => s.status === "remote_only" && !!s.headVersionId) ?? [];
  if (!saves.length) return null;
  const pull = (id: string) => req.run(async () => {
    const res = await cloudPull(id, group);
    if (res.status !== "downloaded") return;
    load();
    return t("cloud.pulled", { file: res.localId });
  });
  return (
    <Card title={t("cloud.availableToDownload")}>
      <div className="items">
        {saves.map((s) => (
          <div key={s.id} className="item">
            <Icon name="save" />
            <div className="item-tx"><b>{s.label || s.summary?.player || s.id.slice(0, 8)}</b>
              <small>{s.summary ? `${s.summary.team} · Lv.${s.summary.level}` : formatDate(s.headCreatedAt, i18n.language)}</small></div>
            <Sk size="sm" icon="import" disabled={req.busy} onClick={() => void pull(s.id)}>{t("cloud.download")}</Sk>
          </div>
        ))}
      </div>
    </Card>
  );
}

/** The devices signed in; any other than this one can be signed out. */
function Devices({ req }: { req: Request }) {
  const { t, i18n } = useTranslation();
  const mounted = useMounted();
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  useEffect(() => { accountDevices().then((d) => { if (mounted.current) setDevices(d); }).catch(() => {}); }, [mounted]);
  if (!devices.length) return null;
  const revoke = (id: string) => req.run(async () => { await accountRemoveDevice(id); setDevices((list) => list.filter((d) => d.id !== id)); });
  return (
    <Card title={t("account.devicesTitle")}>
      <div className="items">
        {devices.map((d) => (
          <div key={d.id} className="item">
            <Icon name="monitor" />
            <div className="item-tx"><b>{d.name} {d.current && <Tag tone="ok">{t("account.currentDevice")}</Tag>}</b>
              <small>{d.platform} · {formatDate(d.lastSeenAt, i18n.language)}</small></div>
            {!d.current && <Sk size="sm" disabled={req.busy} onClick={() => void revoke(d.id)}>{t("account.revokeDevice")}</Sk>}
          </div>
        ))}
      </div>
    </Card>
  );
}

/** Deleting the account: folded, so that it stays discreet (decision 0011). */
function DeleteAccount({ req, onRefresh }: { req: Request; onRefresh: () => void }) {
  const { t, i18n } = useTranslation();
  const [sure, setSure] = useState(false);
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!sure) return;
    await req.run(async () => {
      const res = await accountDelete(password, code);
      setPassword("");
      setCode("");
      setSure(false);
      onRefresh();
      return t("account.deletionScheduledNotice", { date: formatDate(res.deletionScheduledFor, i18n.language) });
    });
  };
  return (
    <More label={t("account.privacySummary")}>
      <form className="cloud-danger-body" onSubmit={(e) => void submit(e)}>
        <p>{t("account.deleteWarning")}</p>
        <div className="cloud-form-row">
          <label className="cloud-field-label">
            <span>{t("account.deletePassword")}</span>
            <input
              className="field sm"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
          </label>
          <label className="cloud-field-label">
            <span>{t("account.deleteTotp")}</span>
            <input
              className="field sm"
              inputMode="numeric"
              autoComplete="one-time-code"
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
          </label>
        </div>
        <label className="cloud-check">
          <input
            type="checkbox"
            checked={sure}
            onChange={(e) => setSure(e.target.checked)}
          />
          <span>{t("account.deleteConfirmCheck")}</span>
        </label>
        <div>
          <Sk size="sm" red icon="trash" type="submit" disabled={req.busy || !sure}>
            {t("account.deleteButton")}
          </Sk>
        </div>
      </form>
    </More>
  );
}

/** The whole account, in its window on the Solo side and on its page on the Multiplayer one. */
export function AccountPanel({ status, game, online, onRefresh }: {
  status: AccountStatus; game?: Game; onRefresh: () => void;
  /** Asked before playing online: the way in says so. */
  online?: boolean;
}) {
  const { t } = useTranslation();
  const req = useRequest();
  const mounted = useMounted();
  const group = game ? cloudGroupForGame(game) : null;
  const [sanctions, setSanctions] = useState<AccountSanction[] | null>(null);
  const [sanctionsError, setSanctionsError] = useState<string | null>(null);
  useEffect(() => {
    if (!status.signedIn) { setSanctions(null); return; }
    setSanctionsError(null);
    accountSanctions().then((s) => { if (mounted.current) setSanctions(s); }).catch((e) => { if (mounted.current) setSanctionsError(cloudErrorText(e, t)); });
  }, [status.signedIn, mounted, t]);
  return (
    <>
      <Said req={req} />
      {!status.signedIn ? <SignIn online={online} req={req} onRefresh={onRefresh} /> : (
        <>
          {/* Nothing about sanctions for the players who have none; the others see them first. */}
          {(sanctionsError || !!sanctions?.length) && <Sanctions list={sanctions} error={sanctionsError} req={req} onChange={(list) => { setSanctions(list); onRefresh(); }} />}
          <Profile status={status} req={req} onRefresh={onRefresh} />
          <LegalDocuments status={status} req={req} onRefresh={onRefresh} />
          {group && <CloudOnly key={game?.id} group={group} req={req} />}
          <Devices req={req} />
          <DeleteAccount req={req} onRefresh={onRefresh} />
        </>
      )}
    </>
  );
}
