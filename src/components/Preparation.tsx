// Premier lancement et préparation du jeu (feuille de route 2.3.e-6) : déposer la cartouche,
// puis suivre la fabrication du jeu (côté Rust : src-tauri/src/prepare.rs).
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, Bar, Sk } from "./ui";
import { Icon } from "../icons/Icon";
import { TokenForm, UpdateProgress } from "./News";
import type { Running } from "../lib/updates";
import { inTauri } from "../lib/backend";
import { cancelPrepare, mockPrepError, mockPrepStep, openFolder, pickCartridge, prepareGame, type PrepStep, type Readiness } from "../data/source";

/** Les quatre temps de la préparation, et la part de chacun dans la barre. */
const phases = [
  { id: "cartouche", steps: ["lire", "verifier", "copier", "paquet", "extraire"], from: 0, to: 0.12 },
  { id: "traduire", steps: ["telecharger", "verifierTelechargement", "installerCompilateur", "recompiler"], from: 0.12, to: 0.2 },
  { id: "compiler", steps: ["compiler"], from: 0.2, to: 0.96 },
  { id: "lier", steps: ["lier", "fini"], from: 0.96, to: 1 },
] as const;

/** La part de chaque étape dans son temps : celles qui durent le plus comptent plus. Le
 *  téléchargement du compilateur n'a lieu que sous Windows, et une seule fois. */
const share: Record<string, [number, number]> = {
  lire: [0, 0.1], verifier: [0.1, 0.4], copier: [0.4, 0.5], paquet: [0.5, 0.85], extraire: [0.85, 1],
  telecharger: [0, 0.8], verifierTelechargement: [0.8, 0.85], installerCompilateur: [0.85, 0.9], recompiler: [0.9, 1],
};

function overall(s: PrepStep | null): { phase: number; value: number } {
  if (!s) return { phase: 0, value: 0 };
  const phase = Math.max(0, phases.findIndex((p) => (p.steps as readonly string[]).includes(s.step)));
  const p = phases[phase];
  let inside = Math.max(0, s.progress);
  const range = share[s.step];
  if (range) inside = range[0] + (range[1] - range[0]) * Math.max(0, s.progress);
  if (s.step === "fini") inside = 1;
  return { phase, value: p.from + (p.to - p.from) * inside };
}

type Props = {
  state: Readiness; returning: boolean; onReady: () => void; onRefresh: () => void; onImportInstall: () => void;
  /** Sans kit : le jeton, puis le téléchargement du kit (mises à jour, updates.rs). */
  kit: { token: boolean; running: Running | null; error: string | null; onToken: (t: string) => Promise<unknown>; onDownload: () => void };
};

/** Les messages du côté Rust commencent par une minuscule (ils suivent souvent un « : »). */
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function Preparation({ state, returning, onReady, onRefresh, onImportInstall, kit }: Props) {
  const { t } = useTranslation();
  const [step, setStep] = useState<PrepStep | null>(mockPrepStep);
  const [busy, setBusy] = useState(!!mockPrepStep);
  const [error, setError] = useState<string | null>(mockPrepError);
  const [over, setOver] = useState(false);

  const start = (cartridge?: string) => {
    setError(null);
    setStep(null);
    setBusy(true);
    prepareGame(cartridge).catch((e) => { setBusy(false); setError(String(e).replace(/^Error: /, "")); });
  };

  // Les étapes et la fin, envoyées par le côté Rust.
  useEffect(() => {
    if (!inTauri) return;
    let offs: (() => void)[] = [];
    import("@tauri-apps/api/event").then(({ listen }) => Promise.all([
      listen<PrepStep>("prepare-step", (e) => setStep(e.payload)),
      listen<{ ok: boolean; error: string | null }>("prepare-done", (e) => {
        setBusy(false);
        if (e.payload.ok) onReady();
        else { setError(e.payload.error ?? "?"); onRefresh(); }
      }),
    ])).then((fs) => { offs = fs; });
    return () => offs.forEach((f) => f());
  }, [onReady, onRefresh]);

  // La cartouche déposée sur la fenêtre.
  useEffect(() => {
    if (!inTauri || state !== "needsCartridge") return;
    let off: (() => void) | undefined;
    import("@tauri-apps/api/webview").then(({ getCurrentWebview }) => getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "over" || p.type === "enter") setOver(true);
      else if (p.type === "leave") setOver(false);
      else if (p.type === "drop") { setOver(false); if (p.paths[0] && !busy) start(p.paths[0]); }
    })).then((f) => { off = f; });
    return () => off?.();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state, busy]);

  // Le jeu est à refaire (mise à jour du kit) : on s'y met tout de suite, la cartouche est déjà là.
  // Une seule fois : après un échec, c'est le joueur qui relance.
  const auto = useRef(false);
  useEffect(() => {
    if (state === "needsBuild" && inTauri && !auto.current && !error) { auto.current = true; start(); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state]);

  // Pas encore de kit : le jeton, puis le téléchargement (une seule fois tout seul).
  const autoKit = useRef(false);
  useEffect(() => {
    if (state === "noSdk" && kit.token && !kit.running && !kit.error && !autoKit.current) { autoKit.current = true; kit.onDownload(); }
  }, [state, kit]);
  if (state === "noSdk") {
    return (
      <div className="page prep">
        <h2 className="prep-h">{t("prep.bienvenue")}</h2>
        <p className="prep-sub">{t(kit.token ? "prep.kitTelechargement" : "prep.kitJeton")}</p>
        {kit.error && (
          <div className="prep-card err">
            <Icon name="info" />
            <div className="tx"><b>{t("prep.kitErreur")}</b><p>{cap(kit.error)}</p></div>
          </div>
        )}
        {!kit.token ? <div className="prep-run"><TokenForm onSave={kit.onToken} /></div>
          : kit.running ? <div className="prep-run"><UpdateProgress running={kit.running} /></div>
          : <Act label={t(kit.error ? "prep.reessayer" : "prep.telecharger")} icon={kit.error ? "refresh" : "import"} onClick={kit.onDownload} />}
      </div>
    );
  }

  const { phase, value } = overall(step);
  const [total, threads] = step?.step === "compiler" ? step.detail.split("|").map(Number) : [0, 0];
  const done = Math.round(Math.max(0, step?.progress ?? 0) * total);

  if (busy || (state === "needsBuild" && !error)) {
    return (
      <div className="page prep">
        <h2 className="prep-h">{t(state === "needsBuild" && !step?.step.match(/lire|verifier|copier|paquet|extraire/) ? "prep.refaireTitre" : "prep.titre")}</h2>
        <p className="prep-sub">{t("prep.attente")}</p>
        <div className="prep-run">
          <div className="prep-total"><Bar value={value} /><em>{Math.round(value * 100)} %</em></div>
          <ol className="prep-steps">
            {phases.map((p, i) => (
              <li key={p.id} className={i < phase ? "done" : i === phase ? "now" : ""}>
                <i>{i < phase ? <Icon name="check" /> : i + 1}</i>
                <span>
                  <b>{t(`prep.phase.${p.id}`)}</b>
                  {i === phase && <small>{p.id === "compiler" && total ? t("prep.fichiers", { done, total, threads })
                    : step ? t(`prep.etape.${step.step}`) + (step.progress >= 0 && step.progress < 1 ? ` ${Math.round(step.progress * 100)} %` : "") : t("prep.etape.depart")}</small>}
                </span>
              </li>
            ))}
          </ol>
          <div className="prep-ft"><Sk size="sm" onClick={() => cancelPrepare()}>{t("app.annuler")}</Sk></div>
        </div>
      </div>
    );
  }

  return (
    <div className="page prep">
      {/* Déjà des sauvegardes : la copie de la cartouche a disparu (dossier local effacé…). */}
      <h2 className="prep-h">{t(state !== "needsCartridge" ? "prep.titre" : returning ? "prep.introuvableTitre" : "prep.bienvenue")}</h2>
      <p className="prep-sub">{t(state !== "needsCartridge" ? "prep.attente" : returning ? "prep.introuvable" : "prep.intro")}</p>
      {error && (
        <div className="prep-card err">
          <Icon name="info" />
          <div className="tx"><b>{t("prep.erreurTitre")}</b><p>{cap(error)}</p></div>
          <Sk size="sm" icon="folder" onClick={() => openFolder("logs").catch(() => {})}>{t("prep.journal")}</Sk>
        </div>
      )}
      {state === "needsCartridge" ? (
        <div className={`prep-drop${over ? " over" : ""}`} onClick={() => pickCartridge().then((p) => p && start(p)).catch((e) => setError(String(e).replace(/^Error: /, "")))}>
          <Icon name="cart" />
          <div className="tx">
            <b>{t("prep.deposer")}</b>
            <p>{t("prep.deposerTexte")}</p>
          </div>
          <Sk size="lg" on icon="import">{t("prep.choisir")}</Sk>
        </div>
      ) : (
        <Act label={t("prep.reessayer")} icon="refresh" onClick={() => start()} />
      )}
      {state === "needsCartridge" && !returning && (
        <div className="prep-more">
          <p>{t("prep.ancienne")}</p>
          <Sk size="sm" icon="folder" onClick={onImportInstall}>{t("parametres.reprendre.bouton")}</Sk>
        </div>
      )}
    </div>
  );
}
