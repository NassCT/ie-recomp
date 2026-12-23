import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "../ui";
import { accountResendVerification, type AccountProfile } from "../../lib/cloud";
import { BirthYear } from "../account/Profile";
import { Card, Said } from "../account/parts";
import { useRequest } from "../account/useRequest";

/** How often the account is read again while the player confirms the address in the browser. */
const CHECK_MS = 5000;

/** What the account still needs before playing online: the address confirmed, the year of birth.
 *  Nothing to press once the link is opened: the page goes on by itself. */
export function BeforePlaying({ profile, onRefresh }: { profile: AccountProfile; onRefresh: () => void }) {
  const { t } = useTranslation();
  const req = useRequest();
  const waiting = !profile.emailVerified && !!profile.email;
  useEffect(() => {
    if (!waiting) return;
    const id = window.setInterval(() => { if (!document.hidden) onRefresh(); }, CHECK_MS);
    return () => window.clearInterval(id);
  }, [waiting, onRefresh]);
  return (
    <Card title={t(profile.emailVerified ? "multi.before.ageTitle" : "multi.before.emailTitle")}>
      {profile.emailVerified ? (
        <BirthYear req={req} onRefresh={onRefresh} />
      ) : profile.email ? (
        <>
          <p>{t("multi.before.emailText", { email: profile.email })}</p>
          <div className="card-actions">
            <Sk size="sm" icon="refresh" disabled={req.busy} onClick={() => void req.run(async () => { await accountResendVerification(); return t("multi.before.emailSent"); })}>
              {t("multi.before.emailAgain")}
            </Sk>
          </div>
        </>
      ) : <p>{t("multi.before.noEmail")}</p>}
      <Said req={req} />
    </Card>
  );
}
