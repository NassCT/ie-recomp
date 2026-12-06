; Installer hooks (tauri.conf.json, bundle.windows.nsis.installerHooks).
;
; Before 0.1.2 the launcher was installed as "IE Recomp" in %LOCALAPPDATA%\IE Recomp. Since then it
; is "Inazuma Eleven Recomp", in its own folder, so an update left the old copy behind: its Start
; menu entry, its icon, its old version. After each install, remove that old copy: its program,
; its uninstaller, its shortcuts and its entry in Windows' app list. Only those files: the same
; folder holds the player's game, cartridge and downloads, which stay.
!macro NSIS_HOOK_POSTINSTALL
  ${If} "$INSTDIR" != "$LOCALAPPDATA\IE Recomp"
    Delete "$LOCALAPPDATA\IE Recomp\IE Recomp.exe"
    Delete "$LOCALAPPDATA\IE Recomp\ie2-launcher.exe"
    Delete "$LOCALAPPDATA\IE Recomp\uninstall.exe"
    Delete "$SMPROGRAMS\IE Recomp.lnk"
    Delete "$SMPROGRAMS\IE Recomp\IE Recomp.lnk"
    RMDir "$SMPROGRAMS\IE Recomp"
    Delete "$DESKTOP\IE Recomp.lnk"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\IE Recomp"
    DeleteRegKey HKCU "Software\IE Recomp\IE Recomp"
  ${EndIf}
!macroend
