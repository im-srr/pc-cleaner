# Changelog

All notable changes to PC Cleaner are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [0.6.3] - 2026-12-27

### Fixed

- **Clutter — Large files no longer flags developer toolchain/build directories.** The scanner now skips hidden/dot directories (.rustup, .cargo, .vscode, .gradle, .npm, etc.) as well as 	arget and endor folders, so Rust toolchain files (ustc_driver-*.dll, cargo.exe) and project build outputs are never suggested as deletable clutter.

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
- **Unused-app heuristic:** installed apps display registry `InstallDate`, install age in months, and an "Old install" badge when older than the configurable threshold (Settings Ã¢â€ â€™ unused-app months, default 6). Clearly labelled as an install-age estimate and never auto-uninstalled.

#### Clutter
- **New Clutter page + `clutter.rs`** with cancellable scans for **large files** (Ã¢â€°Â¥50 MB in the user profile, depth-limited, skips AppData/system/reparse points), **developer caches** (npm, Yarn, pnpm, pip, VS Code CachedData, Cargo registry, Gradle, NuGet) plus bounded **`node_modules`** discovery under common project folders, **old installers** in Downloads, and **empty folders** (depth 5, skips AppData/system/hidden/build dirs).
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
- **Native taskbar resource monitor:** optional Win32 layered overlay docked beside the system tray (or floating above the taskbar when the tray area cannot be resolved), drawn by a dedicated Rust worker with GDI (`UpdateLayeredWindow`) Ã¢â‚¬â€ no second WebView and no helper process. Shows network rate, CPU, GPU, memory and disk with 1 s / 2 s / 5 s refresh, click-through by default, per-metric toggles and `--` for missing sensors. GPU/disk counters use native PDH.

#### Tweaks
- **Curated Tweaks workspace** (new Tweaks page + `tweaks.rs`) with 10 reversible tweaks: Power plan (Balanced / High performance / Power saver), Best performance visual effects, Show file extensions, Turn off advertising ID, Disable tailored experiences, Turn off suggested content, Disable Windows feedback requests, Minimize diagnostic data (policy), Disable telemetry service (DiagTrack), and Disable SysMain (Superfetch).
- Every tweak saves its original state server-side (`%APPDATA%\PC-Cleaner\Tweaks\state.json`) before applying, supports individual **Revert** and **Restore all**, uses native Windows/registry APIs only, and admin-gated entries re-check process elevation.

#### Signed auto-update
- Added Tauri updater + process plugins (`tauri-plugin-updater`, `tauri-plugin-process`, `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process`) and capability permissions `updater:default` / `process:default`.
- `bundle.createUpdaterArtifacts: true` with minisign keypair; public key and `plugins.updater` endpoint (`https://github.com/im-srr/pc-cleaner/releases/latest/download/latest.json`) live in `tauri.conf.json`. Private key is never committed.
- `.github/workflows/release.yml` passes `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets to tauri-action, generates/upload `latest.json` (preferring NSIS), and keeps draft-release behavior.
- Settings Ã¢â€ â€™ Updates now uses the signed updater on manual click: shows an Update dialog with version, release notes, size and download progress, then installs and relaunches; "Later" dismisses. Handles "up to date" and errors gracefully, falling back to the existing native WinHTTP check and Releases link. Nothing runs at startup.

#### Settings, shortcuts & polish
- **Settings export/import:** `export_settings` writes validated settings JSON to `%APPDATA%\PC-Cleaner\exports\settings-YYYYMMDD-HHMMSS.json`; `import_settings(path)` validates the path stays inside that exports directory, parses and sanitizes the file, saves it and updates the monitor/taskbar. Settings UI adds Export settings and Import settings controls with confirmation and toasts.
- **Keyboard shortcuts:** `Ctrl+1` Ã¢â‚¬Â¦ `Ctrl+9` switch sidebar pages in nav order; ignored while typing in inputs/textareas or while a dialog is open.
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
- **Lightweight launch monitoring.** The persistent sampler splits into a light mode (Smart Care: CPU, memory, disks only Ã¢â‚¬â€ no process handles, network refresh or DXGI enumeration) and a full mode (Performance: process list, network, GPU). Launching the app and viewing Smart Care no longer enumerates all processes or loads GPU adapters.
- **Explicit confirmation for Smart Care cleanup.** "Clean safe junk" now opens a confirmation dialog before moving anything; every file-moving, registry-deleting and purge action is confirmed.
- **Proper Windows binary metadata.** Bundle publisher, copyright, category, short/long description, homepage and license are embedded in the built executables and installer.
- Native registry backups now use a typed JSON format (`%APPDATA%\PC-Cleaner\Backups\registry\backup-<ts>\backup-N.json` + `manifest.json`) with hex-encoded raw values and type codes; restore validates hive/path roots and recreates keys/values natively. Legacy v0.2.0 `.reg` backups are listed but reported as not restorable in this format.
- Added tests for registry backup serialization, allowed key roots, version comparison and existing safety logic.
- **Hardened registry/safety validation:** registry cleanup paths must be component-aligned strictly below a known scan root (a root itself or a sibling like `...\RunSomething` is rejected), value deletion is only allowed on exact Run roots, and admin-required cleanup commands now re-check actual process elevation server-side instead of trusting the frontend `isAdmin` flag.
- Leftover scanning now reads Program Files locations from the environment instead of hard-coding `C:\`.

### Changed

- Settings Ã¢â€ â€™ About update row now explains that no background network checks run and the manual check uses Windows' built-in HTTP client.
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
- **Monitor CPU readings and overhead** Ã¢â‚¬â€ replaced per-call `Monitor::new()` with a persistent sampler thread that only samples while a live view is active.
- **Startup no longer blocks or pegs CPU** Ã¢â‚¬â€ scans run lazily per page with progress and cancellation; heavy directory walks are cancellable.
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
