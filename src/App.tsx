import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { TitleBar } from "./components/TitleBar";
import { Nav, pages, type PageId } from "./components/Nav";
import { Footer, type Hint } from "./components/Footer";
import { GameMenu, LangMenu, SaveMenu } from "./components/Menus";
import { News } from "./components/News";
import { Accueil } from "./pages/Accueil";
import { Sauvegardes } from "./pages/Sauvegardes";
import { Mods } from "./pages/Mods";
import { Succes } from "./pages/Succes";
import { Galerie } from "./pages/Galerie";
import { Parametres } from "./pages/Parametres";
import { achievements, games, mods as initialMods, saves, shots, version } from "./data/mock";
import { Art } from "./lib/art";
import { languages, setLanguage } from "./i18n";

type Menu = "save" | "lang" | "game" | null;

const hints: Record<PageId, [Hint, string][]> = {
  accueil: [["A", "aide.jouer"], ["B", "aide.retour"], ["LR", "aide.onglets"], ["K", "aide.rechercher"]],
  sauvegardes: [["A", "aide.jouer"], ["UD", "aide.choisir"], ["X", "aide.dupliquer"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  mods: [["A", "aide.activer"], ["UD", "aide.choisir"], ["Y", "aide.options"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  succes: [["UD", "aide.parcourir"], ["X", "aide.filtrer"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  galerie: [["A", "aide.agrandir"], ["X", "aide.copier"], ["Y", "aide.supprimer"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
  parametres: [["UD", "aide.choisir"], ["A", "aide.modifier"], ["B", "aide.retour"], ["LR", "aide.onglets"]],
};

/** Lit l'état initial dans l'adresse (#page/menu), pratique pour les captures et le développement. */
function fromHash(): { page: PageId; menu: Menu; news: boolean } {
  const [p, m] = location.hash.slice(1).split("/");
  const page = (pages.some(([id]) => id === p) ? p : "accueil") as PageId;
  return { page, menu: (["save", "lang", "game"].includes(m) ? m : null) as Menu, news: m === "news" };
}

export default function App() {
  const { t, i18n } = useTranslation();
  const init = useMemo(fromHash, []);
  const [page, setPage] = useState<PageId>(init.page);
  const [menu, setMenu] = useState<Menu>(init.menu);
  const [news, setNews] = useState(init.news);
  const [saveId, setSaveId] = useState(saves[0].id);
  const [gameId, setGameId] = useState(games[0].id);
  const [music, setMusic] = useState(true);
  const [mods, setMods] = useState(initialMods);
  const langs = useMemo(languages, []);

  const save = saves.find((s) => s.id === saveId)!;
  const game = games.find((g) => g.id === gameId)!;
  const toggleMenu = (m: Exclude<Menu, null>) => setMenu((cur) => (cur === m ? null : m));
  const play = () => console.info("Lancer le jeu avec la sauvegarde", saveId); // branché en 2.3.e-4

  // Clavier : Échap ferme, LB/RB (ou Q/E) changent d'onglet.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { setMenu(null); setNews(false); }
      const i = pages.findIndex(([id]) => id === page);
      if (e.key === "q" || e.key === "e") setPage(pages[(i + (e.key === "e" ? 1 : pages.length - 1)) % pages.length][0]);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [page]);

  const home = page === "accueil";
  return (
    <div className="app">
      <Art id="a05" className={`backdrop${home ? "" : " banner"}`} />
      <div className={`speed${home ? "" : " banner"}`} />
      <TitleBar game={game} langName={langs.find((l) => l.code === i18n.language)?.name ?? i18n.language} menu={menu}
        hasUpdate music={music} onMenu={toggleMenu} onUpdate={() => setNews(true)} onMusic={() => setMusic(!music)} />
      <Nav page={page} onPage={(p) => { setPage(p); setMenu(null); }} />

      {home && <Accueil save={save} count={saves.length} menuOpen={menu === "save"} onChange={() => toggleMenu("save")} onPlay={play} />}
      {page === "sauvegardes" && <Sauvegardes saves={saves} current={saveId} onPick={setSaveId} onPlay={play} />}
      {page === "mods" && <Mods mods={mods} onToggle={(id, on) => setMods(mods.map((m) => (m.id === id ? { ...m, enabled: on } : m)))} />}
      {page === "succes" && <Succes list={achievements} save={save} />}
      {page === "galerie" && <Galerie shots={shots} saveName={t("accueil.carteNom", { joueur: save.player, chapitre: save.chapter })} />}
      {page === "parametres" && <Parametres />}

      <Footer hints={hints[page]} update={version.available} onNews={() => setNews(true)} />

      {(menu || news) && <div className="veil" onClick={() => { setMenu(null); setNews(false); }} />}
      {menu === "save" && <SaveMenu saves={saves} current={saveId} onPick={(id) => { setSaveId(id); setMenu(null); }} onManage={() => { setPage("sauvegardes"); setMenu(null); }} />}
      {menu === "lang" && <LangMenu langs={langs} current={i18n.language} onPick={(c) => { setLanguage(c); setMenu(null); }} />}
      {menu === "game" && <GameMenu games={games} current={gameId} onPick={(id) => { setGameId(id); setMenu(null); }} />}
      {news && <News version={version.available} onClose={() => setNews(false)} />}
    </div>
  );
}
