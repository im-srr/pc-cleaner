# Security Policy

PC Cleaner is a local-only Windows cleanup utility. It has no accounts, telemetry, cloud sync, or background network activity, and its runtime never spawns hidden console helpers (`cmd`, `curl`, `reg`, PowerShell).

## Security design (v0.2.1+)

- **Local data only:** settings, activity history, Purge Bin, backups and logs stay under `%APPDATA%\PC-Cleaner` and `%LOCALAPPDATA%\PC-Cleaner`.
- **No background collection:** scans only run when you open a page or press Scan; nothing is scanned, deleted or downloaded at launch.
- **No hidden child processes:** links/folders open via `ShellExecuteEx`; the optional manual update check uses native Windows WinHTTP; registry backup/restore uses Win32 registry APIs directly.
- **Deletion safety:** cleanup targets must be strictly inside a per-category allowlisted root, with traversal, protected system locations, symlinks/reparse points and excluded folders rejected. Cleaned files/folders move to a manifest-backed Purge Bin first.
- **Registry safety:** only keys strictly under known Uninstall/Run/App Paths roots can be modified, with a native typed snapshot saved before deletion. Admin-required actions re-check real process elevation server-side.
- **Least privilege:** the app runs as a standard user; it never requests elevation silently and there is no background service, driver or scheduled task.
- **WebView isolation:** only local bundled assets are loaded under a restrictive CSP; Tauri capabilities are limited to `core:default`; no remote content or eval is used.
- **Network:** the app's own process makes no automatic requests. The manual "Check for updates" call sends a single HTTPS HEAD to GitHub and validates the response host. Microsoft's signed WebView2 runtime is launched with background networking, component updates, sync and domain-reliability disabled (the runtime may still maintain its own connections).

## Reporting a vulnerability

Please report suspected security vulnerabilities privately using GitHub's **Security → Report a vulnerability** (Security Advisories) on this repository rather than opening a public issue with exploit details. Include the version, reproduction steps and impact. We aim to acknowledge reports promptly and fix confirmed issues in a patch release.

## Antivirus false positives

Because PC Cleaner is not code-signed yet, heuristic scanners can flag unsigned utilities that move files or edit registry keys when you explicitly ask them to. v0.2.1 removed the controllable heuristic triggers; see the README's **Antivirus & code signing** section. If an engine flags the app, verify the installer SHA-256 from the GitHub Release, submit the file and detection name to the vendor as a false positive, and prefer running official builds only.
