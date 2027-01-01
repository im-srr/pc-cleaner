# Security policy

## Reporting vulnerabilities

Report suspected vulnerabilities privately through the repository's [security page](https://github.com/im-srr/revive-pc-cleaner/security). Use GitHub private vulnerability reporting if enabled. Include the affected version, a concise description, reproduction steps and impact. Avoid publishing exploit details or private user data in public issues. We aim to acknowledge reports promptly and fix confirmed issues in a patch release.

## Security model

Revive PC Cleaner performs local cleanup and maintenance operations. It requires no account and collects no telemetry. Settings, activity history, Purge Bin records, registry backups, tweak state and settings exports stay locally under `%APPDATA%\Revive PC Cleaner` and `%LOCALAPPDATA%\Revive PC Cleaner`. Settings imports are restricted to existing `.json` files (≤512 KB) directly inside `%APPDATA%\Revive PC Cleaner\exports`, with traversal/reparse/protected-root checks and full sanitization.

Since v0.9.0 the app does make background GitHub requests for update availability notifications and total release download counts; it is not completely network-free. WebView2 may also have its own network behavior.

## Safeguards

- **Cleanup roots and protected paths:** cleanup targets must be strictly inside a per-category allowlisted root; traversal, protected Windows/Program Files/AppData roots, symlinks/reparse points and excluded folders are rejected. Scans are bounded and clean commands re-validate every path and admin requirement server-side.
- **Purge Bin first:** eligible file and folder cleanup moves items into a manifest-backed Purge Bin (`%LOCALAPPDATA%\Revive PC Cleaner\PurgeBin`) before removal; restore, permanent delete and retention pruning are explicit actions. Failed removals stay listed with their error instead of creating orphan payloads.
- **Registry safety:** only keys strictly under known Uninstall/Run/App Paths roots can be modified, with a native typed JSON snapshot saved under `%APPDATA%\Revive PC Cleaner\Backups\registry` before deletion. Restore uses Win32 registry APIs directly; no `reg.exe`/PowerShell helpers.
- **Tweaks and startup:** every tweak saves its original registry/visual/power value under `%APPDATA%\Revive PC Cleaner\Tweaks\state.json` before applying, with per-tweak Revert and Restore all. Startup registry entries are backed up as native JSON before removal; Startup shortcuts move to the Purge Bin.
- **Store/Appx safety:** listing uses native WinRT `PackageManager`; only curated optional inbox packages plus explicitly removable current-user Store/MSIX packages are offered, with a server-side Protected-package guard for Windows shell/runtime components.
- **Process controls:** System32/SysWOW64, critical and self processes are protected and refused server-side (System32 Stop is disabled in UI). Service-like/important processes show extra caution and recovery guidance.
- **No hidden child processes:** links/folders open via `ShellExecuteEx`; update checks use native WinHTTP or the Tauri updater plugin; registry, startup, tweaks and Store operations use Win32/WinRT APIs directly; the taskbar overlay is drawn in-process. The only child processes are explicit, visible launches: an application's own uninstaller and the signed updater installer after confirmation.
- **WebView isolation:** only local bundled assets are loaded under a restrictive CSP; Tauri capabilities are limited to `core:default`, `updater:default` and `process:default`. WebView2 is launched with background networking, component updates, sync and domain reliability disabled (the runtime may still maintain its own connections).
- **Explicit confirmations:** cleanup, clutter moves, uninstall-related leftover cleanup, registry fixes, tweak apply/revert, startup removal, restore, settings import, process stop and Purge Bin purge ask for confirmation first.

## Privileges and updates

Normal app launches request administrator privileges starting in v0.9.0 using the Windows `runas` verb. Quiet `--startup` launches remain non-elevated so Windows logon is not blocked by UAC. There is no `requireAdministrator` manifest, background service, driver or scheduled task; privileged commands still validate their inputs and elevation server-side.

Since v0.9.0 a background GitHub check runs shortly after launch and every six hours to notify when a newer release exists, and release download totals are cached for ten minutes. Notification only points to Settings → Check for updates; installation is always a separate explicit action.

The updater uses signed artifacts and verifies the installer's minisign signature against the public key embedded in `src-tauri/tauri.conf.json` before installation. Private signing keys stay outside the repository and are supplied to CI through protected `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets. Windows Authenticode signing and the updater's minisign signature are separate mechanisms; the installers are not Authenticode-signed.

## Network access

The app's own process makes these GitHub requests: background release checks and download-count statistics (WinHTTP), the manual signed update check/download, the fallback release check, the update asset size probe (restricted to this repository's release asset URLs), and links you click (Releases, repository, data folder). No cleanup or scan data is sent anywhere.

## Installer verification and antivirus reports

Obtain installers from [official releases](https://github.com/im-srr/revive-pc-cleaner/releases). Verify the published SHA-256 for the precise version and asset. Do not automatically dismiss antivirus detections or disable protection. If a file is flagged, investigate the detection and, where justified, submit it to the antivirus vendor for review. A matching checksum identifies the published artifact but is not a guarantee of safety.

Because Revive PC Cleaner is not Authenticode-signed yet, heuristic scanners can flag unsigned utilities that move files or edit registry keys. The runtime avoids hidden console helpers and only runs explicit visible installers/uninstallers.

## Maintenance note

This policy reflects behavior through v0.10.1. Maintainers should validate it against the current source and release configuration before future security-sensitive changes, particularly private reporting availability and signing status.
