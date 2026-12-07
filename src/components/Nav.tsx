import { useTranslation } from "react-i18next";
import { Sk } from "./ui";
import type { FilledName } from "../icons/Icon";

export type PageId = "home" | "saves" | "mods" | "achievements" | "gallery" | "editor" | "settings";
export const pages: [PageId, FilledName][] = [
  ["home", "home"], ["saves", "save"], ["mods", "mods"], ["achievements", "trophy"], ["gallery", "image"], ["editor", "pen"], ["settings", "sliders"],
];

export function Nav({ page, onPage }: { page: PageId; onPage: (p: PageId) => void }) {
  const { t } = useTranslation();
  return (
    <nav className="nav">
      {pages.map(([id, icon]) => <Sk key={id} icon={icon} on={page === id} onClick={() => onPage(id)}>{t(`tabs.${id}`)}</Sk>)}
    </nav>
  );
}
