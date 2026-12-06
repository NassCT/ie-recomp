import { useTranslation } from "react-i18next";
import { Sk } from "./ui";
import type { FilledName } from "../icons/Icon";

export type PageId = "accueil" | "sauvegardes" | "mods" | "succes" | "galerie" | "parametres";
export const pages: [PageId, FilledName][] = [
  ["accueil", "home"], ["sauvegardes", "save"], ["mods", "mods"], ["succes", "trophy"], ["galerie", "image"], ["parametres", "sliders"],
];

export function Nav({ page, onPage }: { page: PageId; onPage: (p: PageId) => void }) {
  const { t } = useTranslation();
  return (
    <nav className="nav">
      {pages.map(([id, icon]) => <Sk key={id} icon={icon} on={page === id} onClick={() => onPage(id)}>{t(`onglets.${id}`)}</Sk>)}
    </nav>
  );
}
