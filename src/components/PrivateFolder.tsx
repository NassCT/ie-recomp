import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { Sk } from "./ui";
import { isAndroidLauncher } from "../lib/mobile";

/** Android keeps app-private folders inaccessible to ordinary file browsers.
 *  Show the relevant alternative rather than a button that invokes a PC shell. */
export function PrivateFolder({ label, onOpen, alternative = "export", className = "", nativeAndroid = isAndroidLauncher() }: {
  label: string; onOpen: () => void; alternative?: "export" | "share" | "save"; className?: string; nativeAndroid?: boolean;
}) {
  const { t } = useTranslation();
  if (nativeAndroid) return <span className={`private-folder ${className}`} role="note">
    <Icon name="lock" /><span>{t({ export: "mobileFiles.folderExport", share: "mobileFiles.folderShare", save: "mobileFiles.folderSave" }[alternative])}</span>
  </span>;
  return <Sk size="sm" icon="folder" className={className} onClick={onOpen}>{label}</Sk>;
}
