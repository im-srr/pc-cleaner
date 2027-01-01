; Revive PC Cleaner NSIS installer/uninstaller hooks.
; Included by Tauri's generated installer.nsi through
; bundle.windows.nsis.installerHooks in tauri.conf.json.
;
; Only the post-uninstall hook is used. Tauri inserts it after the application
; files, shortcuts and registry entries have been removed from the system.
; Interactive uninstalls ask whether to keep or permanently delete all
; Revive PC Cleaner user data. Non-interactive uninstalls (silent /S, passive /P and
; updater /UPDATE) never prompt and always keep user data.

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
