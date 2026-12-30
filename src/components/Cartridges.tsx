// The cartridges of each game: the compact region switch (edition-safe on Home, browse tabs in the
// game menu), the per-edition list of compatible cartridges, and the dialog that adds one. The
// launcher recognises the file chosen (SHA-1 and game code, Rust cartridge.rs) and files it under
// its own version, whatever entry it was added from.
import { useRef } from "react";
import { useDialogFocus } from "./Dialogs";
import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { Region, Sk, Tag } from "./ui";
import { cartridgeLanguages } from "../lib/format";
import { useModalClose } from "../lib/nav";
import {
  cartridgeSubtitle,
  cartridgeTitle,
  families,
  showsComingSoon,
  isPreview,
  regionStatus,
  regionsOf,
  sideOf,
  type AddFor,
  type RegionOf,
} from "../lib/cartridges";
import { gameName } from "../data/source";
import type { Game } from "../data/types";

/** A region's full name and language, for a tooltip: "Europe · English". */
export const regionTitle = (t: (k: string, o?: Record<string, unknown>) => string, r: Pick<RegionOf, "region" | "languages">) =>
  [t(`regions.${r.region}`, { defaultValue: r.region }), cartridgeLanguages(r.languages)].filter(Boolean).join(" · ");

/** The cartridges the launcher takes, game by game and edition by edition: each region displays its
 *  exact region · language badge, its added count (e.g. 1/2, 2/2, 2/3) and an individual status pill
 *  for every edition so a partial region never shows a blanket "Added". */
export function Compatible({ games, only }: { games: Game[]; only?: string }) {
  const { t } = useTranslation();
  const list = families(games).filter((f) => !only || f === only);
  return (
    <div className="compat">
      {list.map((f) => {
        const regs = regionsOf(games, f);
        const supportedTotal = regs.reduce((n, r) => n + r.versions.filter((v) => v.supported !== false).length, 0);
        const ownedTotal = regs.reduce((n, r) => n + r.versions.filter((v) => v.ready && v.supported !== false).length, 0);
        const totalClass = supportedTotal > 0 && ownedTotal === supportedTotal ? "full" : ownedTotal > 0 ? "part" : "none";
        return (
          <div key={f} className="compat-game">
            <div className="compat-head">
              <b>{t(`games.family.${f}`, { defaultValue: f })}</b>
              <Tag tone={totalClass === "full" ? "ok" : totalClass === "part" ? "neutral" : "muted"}>{t("cartridges.addedProgress", { have: ownedTotal, total: supportedTotal })}</Tag>
            </div>
            <ul>
              {regs.map((r) => {
                const st = regionStatus(r);
                const fullRegion = regionTitle(t, r);
                const single = r.versions.length === 1;
                const renderPill = (v: Game) => {
                  const added = v.ready && v.supported !== false;
                  const sub = cartridgeSubtitle(t, v);
                  const prev = isPreview(v);
                  const pillTip = [
                    cartridgeTitle(v, "full", t),
                    sub,
                    fullRegion,
                    prev ? t("games.preview") : "",
                    v.supported === false ? t("games.notSupported") : added ? t("cartridges.given") : t("cartridges.notGiven"),
                  ].filter(Boolean).join(" · ");
                  return (
                    <span key={v.id} className={`compat-ed ${v.supported === false ? "off" : added ? "got" : "todo"}`} title={pillTip}>
                      {added ? <Icon name="check" /> : <span className="ed-plus" aria-hidden>+</span>}
                      <span className="ed-tx">
                        <span className="ed-top">
                          <span className="ed-main">{cartridgeTitle(v, "short", t)}</span>
                          {prev && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
                          {showsComingSoon(v) && <Tag tone="soon" title={t("games.comingSoonHint")}>{t("games.comingSoon")}</Tag>}
                        </span>
                        {sub && <span className="ed-sub">{sub}</span>}
                      </span>
                    </span>
                  );
                };
                return (
                  <li key={r.key} className={`compat-row ${st.state}${single ? " single" : ""}${r.supported ? "" : " off"}`}>
                    <div className="compat-rhead">
                      <span className="where">{t(`regions.${r.region}`, { defaultValue: r.region })}</span>
                      <Region code={r.region} title={fullRegion} lang={cartridgeLanguages(r.languages)} />
                      {single ? (
                        <div className="compat-eds inline">
                          {st.state === "unsupported" ? <em>{t("games.notSupported")}</em> : renderPill(r.versions[0])}
                        </div>
                      ) : st.state === "unsupported" ? (
                        <em>{t("games.notSupported")}</em>
                      ) : (
                        <Tag className="compat-ratio" tone={st.state === "full" ? "ok" : st.state === "partial" ? "warn" : "muted"} title={t("cartridges.addedProgress", { have: st.ownedCount, total: st.totalCount })}>
                          {st.ownedCount}/{st.totalCount}
                        </Tag>
                      )}
                    </div>
                    {!single && (
                      <div className="compat-eds">
                        {r.versions.map(renderPill)}
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          </div>
        );
      })}
    </div>
  );
}

/** Adds a cartridge: which ones are taken, then the file. The launcher recognises it and files it
 *  under its own version (a Firestorm cartridge chosen from Blizzard's half stays Firestorm). */
export function AddCartridge({ games, asked, onChoose, onClose }: { games: Game[]; asked: AddFor; onChoose: () => void; onClose: () => void }) {
  const { t } = useTranslation();
  useModalClose(onClose);
  const box = useRef<HTMLDivElement>(null);
  useDialogFocus(box);
  const f = asked.family;
  const half = asked.from ? games.find((g) => g.id === asked.from && sideOf(g)) : undefined;
  return (
    <div ref={box} tabIndex={-1} className="vp modal confirm addcart" role="dialog" aria-modal="true" aria-label={t("cartridges.title")}>
      <div className="hd"><h2>{f ? t("cartridges.titleFor", { game: t(`games.family.${f}`, { defaultValue: f }) }) : t("cartridges.title")}</h2></div>
      <div className="bd">
        <p>{t(half ? "cartridges.introHalf" : "cartridges.intro", { half: half ? gameName(t, half) : "" })}</p>
        <h3>{t("cartridges.compatible")}</h3>
        <Compatible games={games} only={f} />
        <p className="hint">{t("cartridges.detect")}</p>
      </div>
      <div className="ft">
        <Sk size="lg" on icon="folder" onClick={onChoose}>{t("cartridges.choose")}</Sk>
        <Sk size="lg" onClick={onClose}>{t("app.cancel")}</Sk>
      </div>
    </div>
  );
}
