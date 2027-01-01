; Revive PC Cleaner NSIS installer/uninstaller hooks.
; Included by Tauri's generated installer.nsi through
; bundle.windows.nsis.installerHooks in tauri.conf.json.
;
; Only the post-uninstall hook is used. Tauri inserts it after the application
; files, shortcuts and registry entries have been removed from the system.
; Interactive uninstalls ask whether to keep or permanently delete all
; Revive PC Cleaner user data. Non-interactive uninstalls (silent /S, passive /P and
; updater /UPDATE) never prompt and always keep user data.

; ---------- Legacy PC Cleaner cleanup (before installing Revive) ----------
; Older builds installed with product name `pc-cleaner`. When Revive installs,
; silently remove that legacy install, shortcuts and registry entry so Windows
; does not keep two PC Cleaner entries. Old user data folders are kept intact.
!macro NSIS_HOOK_PREINSTALL
  Push $0
  IfFileExists "$LOCALAPPDATA\pc-cleaner\uninstall.exe" 0 revive_legacy_uninstaller_done
    nsExec::ExecToLog 'taskkill /IM pc-cleaner.exe /F /T'
    Pop $0
    nsExec::ExecToLog '"$LOCALAPPDATA\pc-cleaner\uninstall.exe" /S _?=$LOCALAPPDATA\pc-cleaner'
    Pop $0
    Delete "$LOCALAPPDATA\pc-cleaner\uninstall.exe"
    RMDir "$LOCALAPPDATA\pc-cleaner"
  revive_legacy_uninstaller_done:
  ; Fallbacks when the old uninstaller was missing, failed, or the old app was running elevated.
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\pc-cleaner"
  DeleteRegKey HKCU "Software\Rasel\pc-cleaner"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "PC Cleaner"
  Delete "$SMPROGRAMS\pc-cleaner.lnk"
  Delete "$SMPROGRAMS\PC Cleaner.lnk"
  Delete "$DESKTOP\pc-cleaner.lnk"
  Delete "$DESKTOP\PC Cleaner.lnk"
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Silent uninstall (/S): keep user data, never show a prompt.
  IfSilent pc_cleaner_uninstall_keep_data

  ; Updates and passive installs are unattended: keep user data.
  StrCmp $UpdateMode "1" pc_cleaner_uninstall_keep_data
  StrCmp $PassiveMode "1" pc_cleaner_uninstall_keep_data

  ; Tauri's uninstaller confirmation page also has a "Delete the application data"
  ; checkbox (/DELETEAPPDATA sets the same state). Treat that explicit choice as
  ; delete-all so the user is not asked twice.
  StrCmp $DeleteAppDataCheckboxState "1" pc_cleaner_uninstall_delete_data

  MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "Revive PC Cleaner has been uninstalled.$\r$\n$\r$\nYes - Permanently delete ALL Revive PC Cleaner data: the Purge Bin (cleaned items can no longer be restored), settings, registry backups, tweaks state, activity history and exports stored in %LOCALAPPDATA%\Revive PC Cleaner and %APPDATA%\Revive PC Cleaner.$\r$\n$\r$\nNo (default) - Normal uninstall: keep your Revive PC Cleaner data and Purge Bin so items remain restorable if you reinstall." /SD IDNO IDYES pc_cleaner_uninstall_delete_data
  Goto pc_cleaner_uninstall_keep_data

pc_cleaner_uninstall_delete_data:
  SetShellVarContext current
  RMDir /r "$LOCALAPPDATA\Revive PC Cleaner"
  RMDir /r "$APPDATA\Revive PC Cleaner"

pc_cleaner_uninstall_keep_data:
!macroend
