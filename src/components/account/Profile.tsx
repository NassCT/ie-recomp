// The account's profile card.
import { useEffect, useRef, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Tag } from "../ui";
import { formatDate } from "../../lib/format";
import { accountCancelDeletion, accountLogout, accountSetAge, accountTotpEnable, accountTotpSetup, type AccountStatus, type TotpSetup } from "../../lib/cloud";
import { Card } from "./parts";
import { useMounted, type Request } from "./useRequest";
import { birthYearInput, totpCodeInput } from "../../lib/accountInputs";

/** Copy only on explicit request. If the Android WebView denies clipboard
 * access, the same real key/codes remain visible and manually selectable.
 * Nothing is persisted or logged. */
function SecretCopy({ value, label, multiline = false }: { value: string; label: string; multiline?: boolean }) {
  const { t } = useTranslation();
  const input = useRef<HTMLInputElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const mounted = useMounted();
  const turn = useRef(0);
  const [status, setStatus] = useState<"copied" | "manual" | null>(null);
  useEffect(() => { ++turn.current; setStatus(null); }, [value]);
  const copy = async () => {
    const request = ++turn.current;
    try {
      if (!navigator.clipboard) throw new Error("clipboard unavailable");
      await navigator.clipboard.writeText(value);
      if (mounted.current && turn.current === request) setStatus("copied");
    } catch {
      if (!mounted.current || turn.current !== request) return;
      const field = multiline ? area.current : input.current;
      field?.focus(); field?.select();
      setStatus("manual");
    }
  };
  return <div className="cloud-secret">
    <label className="cloud-field-label"><span>{label}</span>
      {multiline ? <textarea ref={area} className="field cloud-code cloud-recovery" readOnly value={value} rows={Math.min(10, Math.max(2, value.split("\n").length))} spellCheck={false} autoComplete="off" />
        : <input ref={input} className="field sm cloud-code" readOnly value={value} spellCheck={false} autoComplete="off" />}
    </label>
    <div className="card-actions"><Sk size="sm" icon="copy" onClick={() => void copy()}>{t("account.twoFactor.copy")}</Sk></div>
    {status && <small className="cloud-muted" role="status">{t(status === "copied" ? "account.twoFactor.copied" : "account.twoFactor.copyManual")}</small>}
  </div>;
}

/** The two-factor code: turned on with an app, then the recovery codes to keep. */
function TwoFactor({ on, password, req, onRefresh }: { on: boolean; password: boolean; req: Request; onRefresh: () => void }) {
  const { t } = useTranslation();
  const [setup, setSetup] = useState<TotpSetup | null>(null);
  /** Turning it on asks for the password first (accounts that have one). */
  const [asking, setAsking] = useState(false);
  const [code, setCode] = useState("");
  const [pw, setPw] = useState("");
  const [recovery, setRecovery] = useState<string[] | null>(null);
  const start = () => {
    if (req.busy || (password && !pw)) return;
    return req.run(async () => { setSetup(await accountTotpSetup(pw)); setPw(""); setAsking(false); });
  };
  const confirm = (e: FormEvent) => {
    e.preventDefault();
    const normalized = totpCodeInput(code);
    if (req.busy || normalized === null) return;
    return req.run(async () => {
      setRecovery(await accountTotpEnable(normalized));
      setSetup(null);
      setCode("");
      onRefresh();
      return t("account.twoFactor.enabled");
    });
  };
  return (
    <>
      {!on && !setup && !asking && !recovery && (
        <div className="cloud-totp">
          <div className="cloud-muted">{t("account.twoFactorHint")}</div>
          <Sk size="sm" disabled={req.busy} onClick={() => (password ? setAsking(true) : void start())}>{t("account.twoFactor.start")}</Sk>
        </div>
      )}
      {asking && !setup && (
        <form className="cloud-totp" onSubmit={(e) => { e.preventDefault(); void start(); }}>
          <label className="cloud-field-label"><span>{t("account.twoFactor.password")}</span>
            <input type="password" className="field sm" autoComplete="current-password" autoFocus value={pw} onChange={(e) => setPw(e.target.value)} /></label>
          <div className="card-actions">
            <Sk size="sm" on disabled={req.busy || !pw} type="submit">{t("account.twoFactor.next")}</Sk>
            <Sk size="sm" disabled={req.busy} onClick={() => { setAsking(false); setPw(""); }}>{t("account.twoFactor.cancel")}</Sk>
          </div>
        </form>
      )}
      {setup && (
        <form className="cloud-totp" onSubmit={(e) => void confirm(e)}>
          <div>{t("account.twoFactor.scan")}</div>
          {setup.qrSvg && <div className="cloud-qr" role="img" aria-label={t("account.twoFactor.scan")} dangerouslySetInnerHTML={{ __html: setup.qrSvg }} />}
          <SecretCopy value={setup.secret} label={t("account.twoFactor.orKey")} />
          <label className="cloud-field-label cloud-totp-code"><span>{t("account.twoFactor.codePh")}</span>
            <input className="field sm" inputMode="numeric" autoComplete="one-time-code" placeholder={t("account.twoFactor.codePh")}
              value={code} onChange={(e) => setCode(e.target.value)} /></label>
          <div className="card-actions">
            <Sk size="sm" disabled={req.busy || totpCodeInput(code) === null} type="submit">{t("account.twoFactor.confirm")}</Sk>
            <Sk size="sm" disabled={req.busy} onClick={() => { setSetup(null); setCode(""); }}>{t("account.twoFactor.cancel")}</Sk>
          </div>
        </form>
      )}
      {recovery && (
        <div className="cloud-totp">
          <div>{t("account.twoFactor.recovery")}</div>
          <SecretCopy value={recovery.join("\n")} label={t("account.twoFactor.recoveryLabel")} multiline />
          <Sk size="sm" onClick={() => setRecovery(null)}>{t("account.twoFactor.done")}</Sk>
        </div>
      )}
    </>
  );
}

/** The year of birth, asked once (the chat of the youngest players is limited). */
export function BirthYear({ req, onRefresh }: { req: Request; onRefresh: () => void }) {
  const { t } = useTranslation();
  const [year, setYear] = useState("");
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const y = birthYearInput(year);
    if (y === null) { req.setError(t("account.errors.badBirthYear")); return; }
    await req.run(async () => { await accountSetAge(y); setYear(""); onRefresh(); return t("account.ageSaved"); });
  };
  return (
    <form onSubmit={(e) => void submit(e)} className="social-inline-form">
      <label className="cloud-field-label social-grow">
        <span>{t("account.birthYearLabel")}</span>
        <input
          className="field sm"
          inputMode="numeric"
          autoComplete="bday-year"
          placeholder="2005"
          value={year}
          onChange={(e) => setYear(e.target.value)}
        />
      </label>
      <Sk size="sm" type="submit" disabled={req.busy || birthYearInput(year) === null}>
        {t("account.saveBirthYear")}
      </Sk>
    </form>
  );
}

/** Who is signed in: e-mail, ways to sign in, two-factor, and the way out. */
export function Profile({ status, req, onRefresh }: { status: AccountStatus; req: Request; onRefresh: () => void }) {
  const { t, i18n } = useTranslation();
  const profile = status.profile;
  return (
    <Card title={t("account.profileTitle")}>
      <dl className="cloud-kv">
        <dt>{t("account.emailLabel")}</dt>
        <dd>
          {profile ? (profile.email ?? <span className="cloud-muted">{t("account.noEmail")}</span>) : "—"}
          {profile?.email && (
            <>
              {" "}
              <Tag tone={profile.emailVerified ? "ok" : "warn"}>
                {t(profile.emailVerified ? "account.verified" : "account.unverified")}
              </Tag>
            </>
          )}
        </dd>
        <dt>{t("account.methodsLabel")}</dt>
        <dd>
          {profile?.signInMethods.length
            ? profile.signInMethods.map((m) => t(`account.methods.${m}`, { defaultValue: m })).join(" · ")
            : "—"}
        </dd>
        <dt>{t("account.twoFactorLabel")}</dt>
        <dd>
          <Tag tone={profile?.totpEnabled ? "ok" : "neutral"}>
            {t(profile?.totpEnabled ? "account.twoFactorOn" : "account.twoFactorOff")}
          </Tag>
          {profile && <TwoFactor on={profile.totpEnabled} password={profile.signInMethods.includes("password")} req={req} onRefresh={onRefresh} />}
        </dd>
      </dl>
      {status.offline && <p>{t("account.offlineCached")}</p>}
      {profile?.deletionScheduledFor && (
        <div className="cloud-bar-err">
          <div>{t("account.pendingDeletionBanner", { date: formatDate(profile.deletionScheduledFor, i18n.language) })}</div>
          <div className="card-actions">
            <Sk size="sm" disabled={req.busy} onClick={() => void req.run(async () => { await accountCancelDeletion(); onRefresh(); return t("account.deletionCancelled"); })}>
              {t("account.cancelDeletion")}
            </Sk>
          </div>
        </div>
      )}
      {profile && !profile.ageDeclared && <BirthYear req={req} onRefresh={onRefresh} />}
      <div className="card-actions">
        <Sk size="sm" disabled={req.busy} onClick={() => void req.run(async () => { await accountLogout(); onRefresh(); return t("account.signedOutNotice"); })}>
          {t("account.signOut")}
        </Sk>
      </div>
    </Card>
  );
}
