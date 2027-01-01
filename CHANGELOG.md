# Changelog

All notable changes to Revive PC Cleaner are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [1.0.1] - 2027-01-01

### Fixed

- **Window close button:** when the taskbar monitor is enabled, closing the window reliably hides it to the system tray (with a one-time tray hint explaining how to reopen or Exit); if hiding fails the app now exits instead of leaving a stuck window. Closing with the monitor off still exits normally. Updated the Smart Care preference hint to explain the close-to-tray behavior.

## [1.0.0] - 2027-01-01

### Added

- **Aurora Veil UI redesign** chosen from the three glass concepts and styled with the frosted-lavender card treatment from Concept C: logo-derived indigo/violet palette and aurora background, floating translucent sidebar, luminous scan orb, frosted stat tiles with meters, cleanup-group rows, and real quick-preference squash toggles on Smart Care.
- **Liquid tab motion:** sidebar navigation uses a stretching, morphing liquid active indicator with spring settling; every segmented tab control (Applications, Clutter, Registry, Settings, Tweaks) now has a liquid-morph sliding thumb.
- New design tokens for light and dark themes (`--app-bg`, `--surface-solid`, `--card-sheen`, `--card-border`, `--card-shadow`, `--nav-active`, `--toggle-off`, `--orb-core`, `--radius-2xl`, `--radius-stat`), with non-blurred solid fallbacks for the low-performance profile and reduced-motion support.
- Smart Care now uses live system stat tiles with progress meters, an interactive scan orb, real app setting toggles (startup, taskbar monitor, monitor metrics) and review links for cleanup groups while preserving all existing backend scan/clean/Purge Bin behavior.

### Changed

- Restyled shared UI components (`Card`, `StatTile`, `Button`, `Toggle`, `Badge`, `PageHeader`, `Dialog`, `ProgressBar`, `ToastStack`, `SegmentedControl`) to the Aurora Veil glass system; toggles now squash and spring on press.
- Updated design-system, architecture, security and README references to the new design language and v1.0.0.

## [0.11.0] - 2027-01-01

### Added

- **Themed NSIS installer skin:** GitHub Desktop-inspired illustrated deep-indigo/violet theme generated from the app logo palette — custom sidebar artwork, installer/uninstaller header images, trimmed app icon for the setup/uninstaller executable, and interactive Finish-page options (create desktop shortcut, launch Revive PC Cleaner).
- **Automatic legacy PC Cleaner cleanup:** the Revive installer now detects the old `pc-cleaner` NSIS install, stops the old process, silently uninstalls it, and removes leftover old uninstall registry keys, Run entry and shortcuts so only one PC Cleaner entry remains. Old user data folders are kept safe.

### Changed

- **Full-bleed app icon everywhere:** removed all outer transparent padding from the icon artwork (content touches the canvas edges at rounded corners) and regenerated every taskbar, tray, installer, sidebar brand and favicon asset.
- Updated architecture/security docs for the installer theme and legacy cleanup hook.

## [0.10.1] - 2027-01-01

### Changed

- **Tighter app icon padding:** trimmed the transparent border baked into the master icon (content now fills ~98% of the canvas instead of ~88%), then regenerated every Windows/taskbar/tray/installer icon and the sidebar/favicon image so the icon matches the visual size of neighboring taskbar apps.

## [0.10.0] - 2027-01-01

### Changed

- **Rebranded to Revive PC Cleaner** with tagline **Windows Cleanup & System Monitoring**: new banner and app icon used across the Windows executable, installers, tray, sidebar brand and favicon; updated window title, About dialog, notifications, startup entry name and per-user data folders (`%APPDATA%\Revive PC Cleaner` / `%LOCALAPPDATA%\Revive PC Cleaner`).
- **GitHub repository slug is now `im-srr/revive-pc-cleaner`:** updater endpoint, release checks, GitHub download statistics, Help/Releases/Star links, package/crate names, identifier and documentation URLs updated.
- Installed the documentation structure patch: redesigned README with the new banner (fixed mojibake encoding), added `CONTRIBUTING.md`, `docs/USER_GUIDE.md`, `docs/DEVELOPMENT.md`, reconciled `SECURITY.md` and `docs/ARCHITECTURE.md` with current behavior, and expanded `.gitignore` for local handoff/zips/tool folders. `.github/workflows/release.yml` is intentionally kept — it builds and signs official releases.

### Fixed

- **Duplicate app launches:** a second launch now detects and focuses the existing Revive PC Cleaner window before elevation (no extra UAC prompt when the window exists) and exits; the Tauri single-instance plugin is also registered as a fallback and focuses the main window instead of opening a second app. Quiet `--startup` launches exit silently if an instance is already running.

## [0.9.1] - 2026-12-31

### Changed

- **Give Star on GitHub button restyled:** black rounded GitHub-style button with the Octocat mark and white "Give Star on GitHub" text, sized to 24 px height to fit cleanly in the 28 px status bar (no clipping), aligned with the version badge.

## [0.9.0] - 2026-12-31

### Added

- **Taskbar monitor right-click → Open app:** the overlay/tray menu now has Open app at the top, bringing the PC Cleaner window to the front.
- **Automatic administrator launch:** normal PC Cleaner launches now request elevation immediately (native `ShellExecuteExW` `runas` relaunch; the old process exits). The quiet `--startup` logon launch remains non-elevated so Windows logon is not blocked by a UAC prompt.
- **GitHub download counter:** the sidebar footer (next to Administrator status) shows total downloads across GitHub Releases, fetched via native WinHTTP from the GitHub API and cached for 10 minutes. No child processes.
- **Update push notifications:** background native check shortly after launch and every 6 hours shows a Windows tray balloon/toast when a newer version is available, once per version (remembered in `%APPDATA%\PC-Cleaner\update-notified.txt`); the message points to Settings → Check for updates.
- **Suggested unnecessary processes:** expanded native list + heuristic (OneDrive, Phone Link, Skype, Cortana, Widgets, Xbox Game Bar, Teams, Spotify, Adobe ARM/CC helpers, Google/Edge updaters/crash helpers, Java/Bonjour/iTunes/Dropbox updaters, generic `*updater.exe` / `*crashhandler.exe` / `*crashreporter.exe` outside System32). Badge renamed **Suggested unnecessary** with hover info explaining why it is suggested.
- **Star on GitHub** button in the bottom-right status bar opens the repository.
- **Service-kill caution + recovery guide:** stopping a process flagged as a Windows service / important component now shows a stronger caution dialog with the process role, and after stopping shows a recovery steps dialog (services.msc Start service, restart `explorer.exe` via Task Manager, sign out/reboot). System32 Stop remains disabled and refused server-side.
- App launch now auto-elevates; app icons and performance features from v0.8.0 retained.

## [0.8.0] - 2026-12-30

### Added

- **Cleanup → Quick Access Links** category: Explorer Quick Access pinned/recent `.lnk` shortcuts (Desktop, Downloads, custom pinned folders) are now listed separately from Jump Lists with a caution/Review badge so Smart Care will not auto-clean them; deletion only removes the shortcut, not the folder it points to. Cleanup scan now uses 7 stages.
- **Performance process table upgraded toward Task Manager UX**: executable icons fetched natively via Shell/icon extraction and cached as PNG data URLs; **Important** badge for critical Windows processes (System, smss, csrss, wininit, winlogon, services, lsass, svchost, dwm, explorer, fontdrvhost, Search, Task Manager, etc.); **Disk** (per-process I/O bytes/sec) and **Network** (per-process Windows I/O-other delta, approximate) columns; PID moved into the Process subtitle; hover/focus info tooltips (`i` dots) on Important / System32 / Possibly unnecessary badges explaining what the process does and whether it is optional.
- **Applications Installed apps now show app icons** from the executable/DisplayIcon via the native icon pipeline (cached; safe fallback icon).
- System32 Stop protection: Stop button disabled for System32 processes in Performance and backend `kill_process` refuses System32 images (verifies via `QueryFullProcessImageNameW`), in addition to critical/self PID rejection.
- Confirmation dialogs remain for all deletions; process kill warning and Store/bloatware removal warnings are in place.

### Fixed

- **Taskbar monitor right-click restored**: the overlay panel is now always hit-testable (intercepts its own area in the empty taskbar strip) and handles right-click directly for the Check for updates / Help / About / Exit menu; no longer relies on click-through hit-test tricks. Left clicks on the panel are safely ignored.
- System32 process termination is blocked server-side and in UI.

## [0.7.0] - 2026-12-30

### Added

- **Open in start-up** setting under Settings → Windows startup: writes/removes the per-user HKCU Run entry `"<exe>" --startup` (no admin required). When the taskbar monitor is enabled, start-up launches PC Cleaner quietly in the system tray.
- **Store app removal** in Applications → Store & bloatware: non-protected Store/MSIX packages now have a Remove button with a confirmation dialog; Windows shell/runtime packages are marked **Protected** and refused server-side. Bloatware removal now also verifies removal against the current user's package list.
- **Rich job progress**: JobProgress now shows the current filename/detail, `current / total`, percentage, elapsed time and live **ETA**, with determinate or indeterminate progress bar for scans and deletions. Added stage progress to Cleanup scans, Leftovers scans and Registry scans/fixes; Clutter deletions and registry fixes report filenames/current counts; Smart Care shows progress while cleaning.
- **Performance process controls**: friendly app name under each process (Shell display name cached per executable, with fallback), **System32** badge, **Possibly unnecessary** badge for known optional background apps, sortable CPU and Memory headers (asc/desc), and a native **Stop** process button with confirmation. Stopping a System32 process shows a strong warning about possible crashes/system instability and requires explicit confirmation.
- **Delete warnings**: Store/bloatware removal and process stop now have confirmation dialogs; Smart Care safe-junk clean already uses a confirmation warning; all previous cleanup dialogs remain.

### Fixed

- **Bloatware packages were not disappearing after Remove**: the list/dedup path used `FindPackages()` (all-user view) while removal affects the current user, leaving removed apps still visible. Listing and removal now enumerate the current user's packages (`FindPackagesByUserSecurityId("")`), remove all matching full-name variants, and verify that the package is gone before reporting success; clear elevation guidance is shown if Windows blocks it.
- **After uninstalling an app**, Applications now stays on the Installed apps tab and refreshes the list instead of redirecting to Leftover Finder; guidance points users there if they want to review leftovers.
- **Click-through option removed from Settings**; click-through is fixed on for hover/left-click pass-through and right-click overlay menu access.
- Cleaned up unused scanner progress emissions and compile warnings.

## [0.6.11] - 2026-12-29

### Fixed

- **Taskbar monitor no longer blinks when switching apps/Task View or clicking the taskbar.** The fullscreen auto-hide was falsely triggered by transient shell surfaces (Windows Input Experience `Windows.UI.Core.CoreWindow`, XAML Task View/taskbar flyouts, maximized windows whose invisible frame reaches the screen edge, and DWM-cloaked windows). Those are now excluded, maximized/cloaked windows ignored, and true fullscreen only hides the overlay after the state persists ~900 ms (hysteresis). A native `EVENT_SYSTEM_FOREGROUND` WinEvent hook also wakes the overlay worker immediately on foreground/taskbar activation to reassert `HWND_TOPMOST`, and the visibility poll reasserts topmost every cycle.
- **Busy cursor on first hover fixed.** The overlay window class registered a null cursor and did not handle `WM_SETCURSOR`, so Windows' app-starting busy cursor stayed visible when hovering the monitor until a click reset it. The class now uses `IDC_ARROW` and `WM_SETCURSOR` explicitly sets the normal arrow cursor.

## [0.6.10] - 2026-12-29

### Changed

- **Taskbar dock gap tightened further:** horizontal window padding reduced from 4 px to **1 px** and the dock gap to the system tray from 1 px to **0 px**. Only the inherent left-aligned value-slot tail (~6 px for `0 %`) remains between the last percentage and the tray chevron (~7 px total, down from ~11 px). Group gap stays 6 px and 10 px reserved padding is unchanged.

## [0.6.9] - 2026-12-29

### Changed

- **Taskbar monitor spacing and tray gap tightened:** group gap reduced from 8 px to **6 px**; value slot reduced from 35 px to **29 px** (still fits 2-digit percentages; expands only when 100 % appears, trimming trailing blank space after 0–99 % values); window horizontal padding reduced from 7 px to **4 px** and dock gap to the system tray from 4 px to **1 px**. Together these cut the empty gap between the monitor's last percentage and the tray chevron roughly in half (~23 px → ~11 px) while keeping 10 px reserved padding and fixed columns.

## [0.6.8] - 2026-12-29

### Changed

- **Taskbar monitor spacing matched to the classic reference layout (option H):** reserved padding is now 10 px (arrow → rate and each label → value), the gap between metric groups is 8 px (rate → CPU/MEM, value → GPU/HDD), the rate column is the tightest 50 px fit (expands only for wider rates), and the value slot is 35 px. Labels and percentage values are left-aligned in their fixed columns (rate right-aligned), DPI-scaled; columns stay fixed when digits change/shrink the large reserved gaps while keeping the 6 px groups readable.

## [0.6.7] - 2026-12-29

### Changed

- **Crisper taskbar monitor text:** replaced GDI grayscale masks with GDI+ grid-fitted AntiAlias rendering (verified sharp against native taskbar text), regular 11 px Segoe UI, wider row gap. Restored accent/success colors **only** on the `↑:` / `↓:` upload/download arrow icons while all labels and values stay neutral theme-aware text.
- **Right-click menu on the taskbar monitor overlay itself:** Check for updates, Help, About, Exit — matching the tray menu (kept). Hover and left-clicks still pass through to the taskbar when Click-through is on; right-clicking the monitor panel now opens its own native popup menu. The panel background stays visually transparent with a 1/255 alpha only so the whole monitor area is hit-testable.

## [0.6.6] - 2026-12-29

### Changed

- **Taskbar monitor readability:** increased spacing between every column/cell (2.5x space width), switched to regular 11 px Segoe UI with neutral dark/light text and slightly larger row gap — closer to the classic compact native meter and no bold text.
- **Tray right-click menu expanded:** Open PC Cleaner, Check for updates, Help, About, Exit. "Check for updates" opens the Settings page and runs the signed update check; Help opens the README; About shows the native version/credits dialog; Exit stops the taskbar monitor and quits.

### Fixed

- **In-use temp files no longer show up as repeated "skipped" failures.** The cleanup and Recent-items scanners now detect files that cannot be moved/deleted because another process holds them open (Windows error 32) and skip them at scan time; any race still reports a clear "file is in use by another process (close the app using it and rescan)" message.

## [0.6.5] - 2026-12-29

### Fixed

- **Browser caches stay visible in Cleanup while the browser is running.** Instead of omitting the cache folders, the scanner now lists them with a "(close browser to clean)" label and marks them as Review (caution), so Smart Care does not attempt locked caches automatically. Close the browser and rescan to clean them safely.

## [0.6.4] - 2026-12-29

### Fixed

- **Cleanup items no longer silently "come back" after cleaning.** Cleanup, Leftovers, Clutter and Registry now report per-item results (movedIds / skippedIds); the UI removes only items that were actually moved, keeps genuinely skipped items (locked/in use, access denied) visible, and shows the backend reason. Previously all selected items disappeared from the list even when the move failed, so the next scan showed the same files again.
- **Admin-only items no longer abort a whole cleanup batch.** Selecting Windows Update cache / system temp / system minidumps without elevation skips only those items with an "Administrator rights required" notice while still cleaning user items. The same per-item rule applies to registry fixes.
- **Browser caches are skipped while that browser is running** (Chrome/Edge/Brave/Opera/Firefox), avoiding unavoidable locked-file failures; close the browser and rescan to clean its cache.
- Large-files scanner (v0.6.3) skips hidden toolchain/build directories (.rustup, .cargo, 	arget, endor, etc.).

### Changed

- **Taskbar monitor redesigned to match the classic native meter:** transparent background (no pill), Segoe UI 12 px regular text, fixed-width columns with right-aligned rate/percentage values so numbers changing from 4 % to 100 % or  .00 KB/s to 12.50 MB/s never shift columns or resize the overlay. Rate uses two decimals ( .00 KB/s, 2.50 MB/s) and percentages render as 4 %.
- **Taskbar monitor keeps running when the main window is closed.** A system tray icon (Open PC Cleaner / Quit) now appears; with the monitor enabled, closing the window hides PC Cleaner to the tray while the native overlay thread keeps running in the same process (no extra helper processes). Right-click tray → Quit to exit fully and stop the monitor.
- Cleanup page explains that skipped items stay listed and Windows/apps may recreate small temp or shader caches after cleaning.
## [0.6.3] - 2026-12-27

### Fixed

- **Clutter â€” Large files no longer flags developer toolchain/build directories.** The scanner now skips hidden/dot directories (.rustup, .cargo, .vscode, .gradle, .npm, etc.) as well as 	arget and endor folders, so Rust toolchain files (ustc_driver-*.dll, cargo.exe) and project build outputs are never suggested as deletable clutter.

## [0.6.2] - 2026-12-27

### Fixed

- Leftover Finder no longer flags folders belonging to installed apps whose registry entry lacks `InstallLocation` (e.g. PotPlayer's `Program Files\DAUM`): ownership now derives from `UninstallString` / `DisplayIcon` / install-location paths, marks the immediate child folder under each scan root as owned, ignores generic publisher tokens (Corp/Inc/Software/Technologies/bit/etc.), and targeted post-uninstall leftovers now show the owning app name (`sourceApp` badge in the UI).

## [0.6.1] - 2026-12-27

### Fixed

- **Purge Bin failed removals no longer orphan payloads.** `empty_all()` and `delete_entry()` now keep an entry in `index.json` whenever `remove_dir_all` fails (for example a file in use, access denied, or a locked folder) instead of silently dropping the index entry and leaving an invisible `items/<uuid>/payload` folder behind. `prune_older_than()` already kept failed entries and keeps doing so. The Purge Bin page reports partial failures and keeps the remaining entries listed.
- **Stale entries and orphan payload folders are reconciled on load.** `PurgeBinStore::load()` removes `items/<uuid>` folders not referenced by any index entry (cleaning up payloads left behind by earlier versions) and prunes index entries whose item folder is missing. Legacy loose-file migration is unchanged, saves its migrated index entries, and survives reconciliation on reload.
- **Uninstaller offers keep vs delete-all data.** The NSIS uninstaller hook (`src-tauri/installer-hooks.nsh`, configured via `bundle.windows.nsis.installerHooks`) shows a prompt during interactive uninstall with **No** as the default: **Yes** permanently deletes `%LOCALAPPDATA%\PC-Cleaner` (Purge Bin, restore staging) and `%APPDATA%\PC-Cleaner` (settings, registry backups, tweaks state, activity, exports); **No** performs a normal uninstall and keeps data and the Purge Bin so items remain restorable. Ticking Tauri's "Delete the application data" checkbox also selects delete-all. Silent (`/S`), passive (`/P`) and updater (`/UPDATE`) uninstalls skip the prompt and keep user data.

### Changed

- **Docs:** README gained an **Uninstall** section (both data options, silent behavior, data locations, manual cleanup) and clarified Purge Bin retention and the manual **Remove expired** action; `docs/ARCHITECTURE.md` documents Purge Bin reconciliation, storage and the NSIS uninstaller hook.

## [0.6.0] - 2026-12-25

### Added

#### Applications
- **Deep uninstaller + targeted leftover scan:** installed apps now include hive/key path and an admin flag; Uninstall resolves the registry entry server-side, launches the app's own uninstaller visibly (no hidden window/shell), waits for exit, then runs a targeted leftover scan with `High` / `Medium` / `Low` confidence and remaining-installed-app exclusion. The leftover list shows confidence badges.
- **Startup Manager** (new Startup page): enumerates Run/RunOnce (HKLM/HKCU/WOW6432) and Startup folders with `StartupApproved` state, validated server-side toggles, native registry backup before removal, folder shortcuts moved to the Purge Bin, open-location via validated paths, and admin-gated HKLM actions.
- **Native Store/Appx + bloatware removal (no PowerShell):** `store_apps.rs` uses Windows Runtime `PackageManager::FindPackages` / `RemovePackageAsync` with COM initialized on worker threads. Store packages are listed in a "Store & bloatware" tab; a curated allowlist of 16 optional inbox apps (never Start/Search/Photos/Store/Defender/runtime packages) can be removed per-user with install state and descriptions. Removal is validated server-side against the allowlist.
- **Unused-app heuristic:** installed apps display registry `InstallDate`, install age in months, and an "Old install" badge when older than the configurable threshold (Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ unused-app months, default 6). Clearly labelled as an install-age estimate and never auto-uninstalled.

#### Clutter
- **New Clutter page + `clutter.rs`** with cancellable scans for **large files** (ÃƒÂ¢Ã¢â‚¬Â°Ã‚Â¥50 MB in the user profile, depth-limited, skips AppData/system/reparse points), **developer caches** (npm, Yarn, pnpm, pip, VS Code CachedData, Cargo registry, Gradle, NuGet) plus bounded **`node_modules`** discovery under common project folders, **old installers** in Downloads, and **empty folders** (depth 5, skips AppData/system/hidden/build dirs).
- **Duplicate finder:** groups identical files by size, first 64 KB and full hash; pre-selects every copy except the oldest keeper per group; deletions move to the Purge Bin after confirmation.
- **Space Lens:** folder size analyzer with breadcrumb navigation, per-child size bars and bounded recursive measurement without following links.
- All clutter deletion is validated against category roots, exclusions and reparse points and moves items to the Purge Bin; no child processes.

#### Cleanup expansion
- **Delivery Optimization caches** added to the Windows Update category (SoftwareDistribution and NetworkService cache paths).
- **Windows Error Reporting (WER) folders and CBS logs** added to the Crash category (user + system locations).
- **Recent Items & Jump Lists** privacy category scans `%APPDATA%\Microsoft\Windows\Recent` (`AutomaticDestinations` / `CustomDestinations` included), cancellable and validated against exact allowlist roots before moving to the Purge Bin. Does not touch cookies, history or profiles.
- New admin-tagged targets are caution-labelled and registered in their category allowlist roots.

#### Performance
- **Sparklines** on the Performance page for CPU, memory and network history.
- **Native taskbar resource monitor:** optional Win32 layered overlay docked beside the system tray (or floating above the taskbar when the tray area cannot be resolved), drawn by a dedicated Rust worker with GDI (`UpdateLayeredWindow`) ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â no second WebView and no helper process. Shows network rate, CPU, GPU, memory and disk with 1 s / 2 s / 5 s refresh, click-through by default, per-metric toggles and `--` for missing sensors. GPU/disk counters use native PDH.

#### Tweaks
- **Curated Tweaks workspace** (new Tweaks page + `tweaks.rs`) with 10 reversible tweaks: Power plan (Balanced / High performance / Power saver), Best performance visual effects, Show file extensions, Turn off advertising ID, Disable tailored experiences, Turn off suggested content, Disable Windows feedback requests, Minimize diagnostic data (policy), Disable telemetry service (DiagTrack), and Disable SysMain (Superfetch).
- Every tweak saves its original state server-side (`%APPDATA%\PC-Cleaner\Tweaks\state.json`) before applying, supports individual **Revert** and **Restore all**, uses native Windows/registry APIs only, and admin-gated entries re-check process elevation.

#### Signed auto-update
- Added Tauri updater + process plugins (`tauri-plugin-updater`, `tauri-plugin-process`, `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process`) and capability permissions `updater:default` / `process:default`.
- `bundle.createUpdaterArtifacts: true` with minisign keypair; public key and `plugins.updater` endpoint (`https://github.com/im-srr/pc-cleaner/releases/latest/download/latest.json`) live in `tauri.conf.json`. Private key is never committed.
- `.github/workflows/release.yml` passes `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets to tauri-action, generates/upload `latest.json` (preferring NSIS), and keeps draft-release behavior.
- Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Updates now uses the signed updater on manual click: shows an Update dialog with version, release notes, size and download progress, then installs and relaunches; "Later" dismisses. Handles "up to date" and errors gracefully, falling back to the existing native WinHTTP check and Releases link. Nothing runs at startup.

#### Settings, shortcuts & polish
- **Settings export/import:** `export_settings` writes validated settings JSON to `%APPDATA%\PC-Cleaner\exports\settings-YYYYMMDD-HHMMSS.json`; `import_settings(path)` validates the path stays inside that exports directory, parses and sanitizes the file, saves it and updates the monitor/taskbar. Settings UI adds Export settings and Import settings controls with confirmation and toasts.
- **Keyboard shortcuts:** `Ctrl+1` ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â¦ `Ctrl+9` switch sidebar pages in nav order; ignored while typing in inputs/textareas or while a dialog is open.
- Accessibility polish: aria labels on icon-only Startup actions and labeled update progress.

#### Build tooling
- Added fast iteration scripts: `npm run dev:app` (Tauri dev + HMR), `npm run check:rust`, `npm run test:rust`, `npm run build:fast` (debug build with embedded UI, no installer/LTO), and `npm run build:installer` (release NSIS only). Documented the workflow in the README "Build times & fast iteration" section.

### Security

- Carried forward all v0.2.1 antivirus/security hardening: no hidden `cmd`/`curl`/`reg`/PowerShell child processes from app code, native WinHTTP manual update check, ShellExecute for links/folders, pure-Rust typed registry backups, no startup network request or file deletion, and WebView2 background networking disabled.
- Signed updates are verified against the embedded minisign public key before installation; update download/install only starts from an explicit manual click.
- New commands validate inputs server-side: startup items, uninstall registry entries, Store package allowlist, clutter paths, tweak ids/power plans, settings import path, and the update asset size probe (restricted to this repository's GitHub release URLs).

## [0.2.1] - 2026-12-25

### Security / antivirus hardening

- **WebView2 background traffic disabled.** The Tauri window launches WebView2 with `--disable-background-networking`, `--disable-component-update`, `--disable-sync`, `--disable-domain-reliability` and the standard Tauri feature disables, so the embedded browser does not phone home or update components on its own.
- **Removed every hidden child-process call from the runtime.** `curl.exe` (update check), `cmd /C start` (opening links/folders) and `reg.exe export/import` (registry backup/restore) are gone. Update checks now use Windows' native WinHTTP API; links and folders open through `ShellExecuteEx`; registry backup/restore is implemented in pure Rust through winreg and Win32 registry APIs.
- **Removed startup network activity.** The app no longer contacts GitHub at launch. "Check for updates" in Settings is manual-only; the automatic-check setting and startup toast were removed.
- **Removed startup file deletion.** Purge Bin retention no longer prunes at app start. Expired items are deleted only by an explicit "Remove expired" action on the Purge Bin page (with confirmation).
- **Lightweight launch monitoring.** The persistent sampler splits into a light mode (Smart Care: CPU, memory, disks only ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â no process handles, network refresh or DXGI enumeration) and a full mode (Performance: process list, network, GPU). Launching the app and viewing Smart Care no longer enumerates all processes or loads GPU adapters.
- **Explicit confirmation for Smart Care cleanup.** "Clean safe junk" now opens a confirmation dialog before moving anything; every file-moving, registry-deleting and purge action is confirmed.
- **Proper Windows binary metadata.** Bundle publisher, copyright, category, short/long description, homepage and license are embedded in the built executables and installer.
- Native registry backups now use a typed JSON format (`%APPDATA%\PC-Cleaner\Backups\registry\backup-<ts>\backup-N.json` + `manifest.json`) with hex-encoded raw values and type codes; restore validates hive/path roots and recreates keys/values natively. Legacy v0.2.0 `.reg` backups are listed but reported as not restorable in this format.
- Added tests for registry backup serialization, allowed key roots, version comparison and existing safety logic.
- **Hardened registry/safety validation:** registry cleanup paths must be component-aligned strictly below a known scan root (a root itself or a sibling like `...\RunSomething` is rejected), value deletion is only allowed on exact Run roots, and admin-required cleanup commands now re-check actual process elevation server-side instead of trusting the frontend `isAdmin` flag.
- Leftover scanning now reads Program Files locations from the environment instead of hard-coding `C:\`.

### Changed

- Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ About update row now explains that no background network checks run and the manual check uses Windows' built-in HTTP client.
- Purge Bin page gained a manual "Remove expired" button.

### Known limitations

- Installers are still unsigned. Unsigned cleanup utilities can trigger heuristic detections (e.g. Kaspersky System Watcher `PDM:Trojan.Win32.Generic`); v0.2.1 removes all controllable triggers, but guaranteed trust requires an Authenticode code-signing certificate and vendor whitelisting. See the README "Antivirus & code signing" section.

## [0.2.0] - 2026-12-24

### Added

- **Ink & Azur design system** with dark and light themes, bundled Geist / Geist Mono variable fonts (SIL OFL), tokenised colors, type scale, spacing, radii, elevation and interactive motion (sliding nav indicator, spring toggles, animated progress rings/bars, sliding segmented tabs, toast and dialog choreography, reduced-motion and low-end fallbacks).
- New app shell: sidebar with measured sliding active indicator, bottom status bar (admin state, active job progress, version), toast stack, confirmation dialogs, empty/loading/error states, keyed page transitions.
- **Smart Care** dashboard: bento hero with cleanup score ring, live CPU/memory/disk/uptime tiles, one-click scan across junk, leftovers and registry, safe-junk clean with confirmation-free Purge Bin move and result cards.
- Rebuilt **Cleanup** page with tri-state category selection, action bar, progress + cancel, admin banner and Purge Bin integration.
- **Applications** page: installed applications table with search, and Leftover Finder with its own scan/clean flow (deep uninstaller planned for v0.3.0).
- Rebuilt **Performance** page on a persistent `MonitorService` sampler: live tiles, per-core CPU bars, memory, disks, GPU, network, system info and searchable top-process table.
- Rebuilt **Registry** page: grouped issues, admin-aware fix, `.reg` backups tab with one-click restore, progress + cancel.
- **Purge Bin v2**: manifest-based entries with original path, type, bytes, timestamp, category and source; restore files and folders to original locations; conflict-safe naming; delete single/selected; empty all; retention prune on startup; legacy file migration.
- **Activity** history page backed by `%APPDATA%\PC-Cleaner\activity.jsonl` (cleanups, leftovers, registry fixes, restores, Purge Bin actions).
- **Settings** page: theme, reduced motion, performance profile (auto/low-end/balanced/full with hardware detection), monitor interval, Purge Bin retention, excluded folders, administrator relaunch, data folder, update check.
- Backend foundations: `jobs.rs` (cancel tokens + throttled `job://progress` events), `settings.rs` (validated JSON), `activity.rs`, `admin.rs` (elevated relaunch via `ShellExecuteExW runas`), `profile.rs` (RAM/cores/SSD-HDD detection), `core/paths.rs`, `core/backup.rs`.
- Lightweight update notifier: "Check for updates" compares against the latest GitHub Release via redirect URL; optional startup check shows a toast with a **View release** action. No automatic downloads.
- `svelte-check` added as a dev dependency and `npm run check` now passes with 0 errors / 0 warnings.

### Fixed

- **Cleanup safety check refused nearly every valid target.** Replaced the old "any descendant of a protected root is protected" logic with per-category allowlist-root validation (`validate_allowed_target`), so temp files, browser caches and other eligible items can be cleaned while system locations remain protected.
- **Registry scan ignored Run values and App Paths** because whole scan roots were whitelisted. Whitelist now matches only specific safe Run values; App Paths and Run scans work.
- **Purge Bin lost original paths and could not restore folders**; entries now restore to their original locations and folders are supported.
- **Registry backups are now restorable** from a Backups tab using `reg import`.
- **Monitor CPU readings and overhead** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â replaced per-call `Monitor::new()` with a persistent sampler thread that only samples while a live view is active.
- **Startup no longer blocks or pegs CPU** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â scans run lazily per page with progress and cancellation; heavy directory walks are cancellable.
- Excluded folders in Settings are now honoured by cleanup and leftover scanning/cleaning.

### Known limitations

- Deep uninstaller, Store/AppX apps, unused-app detection and bloatware removal are scheduled for v0.3.0.
- Clutter/Space Lens, duplicate finder and dev-cache cleanup are scheduled for v0.4.0.
- Taskbar resource monitor and Tweaks are scheduled for v0.5.0; signed in-app auto-update for v0.6.0.
- Installers remain unsigned (SmartScreen "Unknown publisher").
- Applications/Lefover Finder matching is still the v0.1 token heuristic; the confidence engine lands in v0.3.0.

## [0.1.0] - 2026-12-24

### Added

- System Monitor (CPU, memory, disks, GPU, network, top processes).
- Junk Cleaner with browser cache, temp files, Windows Update cache, crash dumps and Recycle Bin categories.
- Leftover Finder for folders left behind by uninstalled applications.
- Registry Cleaner for orphaned uninstall entries, invalid startup items and App Paths, with `.reg` backups.
- Purge Bin for restoring or permanently emptying cleaned items.
- Windows installers via Tauri NSIS and MSI bundles.

### Fixed

- Black window on startup caused by using the Svelte 4 `new App()` API with Svelte 5; switched to `mount()`.
- `clean_cleanup`, `clean_registry` and `restore_purge_bin` invoke arguments now use Tauri's expected camelCase keys (`isAdmin`, `entryId`).
- Startup no longer runs every heavy scan at once; scans run lazily when their tab is opened.
- Release instructions clarify that the app must be built with `npm run tauri build` so frontend assets are embedded.
