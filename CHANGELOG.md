# Changelog

All notable changes to PC Cleaner are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added (towards v0.6.0, in progress)

- **Startup Manager** (new Startup page): enumerates Run/RunOnce (HKLM/HKCU/WOW6432) and Startup folders with `StartupApproved` state, validated server-side toggles, native registry backup before removal, folder shortcuts moved to the Purge Bin, open-location via validated paths, admin-gated HKLM actions.
- **Deep uninstaller + targeted leftover scan**: installed apps now include hive/key path/admin flag; Uninstall resolves the registry entry server-side, launches the app's own uninstaller visibly (no hidden window/shell), waits for exit, then runs a targeted leftover scan with `High` / `Medium` / `Low` confidence and remaining-installed-app exclusion. Leftover list shows confidence badges.
- **Native Store/Appx + bloatware removal (no PowerShell):** `store_apps.rs` uses Windows Runtime `PackageManager::FindPackages` / `RemovePackageAsync` with COM initialized on worker threads. Store packages are listed in a new "Store & bloatware" tab; a curated allowlist of 16 optional inbox apps (never Start/Search/Photos/Store/Defender/runtime packages) can be removed per-user and shows install state + descriptions. Removal is validated server-side against the allowlist; 2 new tests (17 total pass).
- **Unused-app heuristic:** installed apps display registry `InstallDate`, age in months, and an "Old install" badge when older than the configurable unused-app threshold (Settings → unusedAppMonths, default 6); clearly labelled as install-age estimate, never auto-uninstalled.
- **Clutter workstream (part 1):** new Clutter page + `clutter.rs` with cancellable scans for **large files** (≥50 MB, user profile, depth-limited, skips AppData/system/dirs), **developer caches** (npm, Yarn, pnpm, pip, VS Code CachedData, Cargo registry, Gradle, NuGet; plus `node_modules` under common project folders (bounded recursive search up to depth 4, never descends into `node_modules`, caches or hidden dirs)) and **old installers** in Downloads. Deletion is validated against per-category roots/exclusions/reparse points and moves everything to the Purge Bin; no hidden child processes.
- **Clutter — empty folders:** added an Empty folders tab + cancellable bounded scan (depth 5, skips AppData/system/hidden/build dirs/reparse points); server-side validation and Purge Bin deletion via the existing `empty_folder` category. `cargo check` and `svelte-check` clean.
- **Cleanup expansion:** Windows Update category now includes Delivery Optimization caches (SoftwareDistribution and NetworkService cache paths); Crash category now includes user + system Windows Error Reporting (WER) folders and Windows CBS logs. All new targets are admin-tagged, caution-labelled and registered in their category allowlist roots.
- **Privacy traces in Cleanup:** new "Recent Items & Jump Lists" category scans files in `%APPDATA%\Microsoft\Windows\Recent` (`AutomaticDestinations` / `CustomDestinations` jump lists too), cancelled via job token and validated against those exact allowlist roots before moving to the Purge Bin. (Does not touch cookies, history or profiles.)
- 4 new Rust tests (uninstall key validation, command parsing, startup validation).

### Added (build tooling)

- Added fast iteration scripts: `npm run dev:app` (Tauri dev + HMR), `npm run check:rust`, `npm run test:rust`, `npm run build:fast` (debug build with embedded UI, no installer/LTO), and `npm run build:installer` (release NSIS only). Documented the workflow in the README "Build times & fast iteration" section.

## [0.2.1] - 2026-12-25

### Security / antivirus hardening

- **WebView2 background traffic disabled.** The Tauri window launches WebView2 with `--disable-background-networking`, `--disable-component-update`, `--disable-sync`, `--disable-domain-reliability` and the standard Tauri feature disables, so the embedded browser does not phone home or update components on its own.
- **Removed every hidden child-process call from the runtime.** `curl.exe` (update check), `cmd /C start` (opening links/folders) and `reg.exe export/import` (registry backup/restore) are gone. Update checks now use Windows' native WinHTTP API; links and folders open through `ShellExecuteEx`; registry backup/restore is implemented in pure Rust through winreg and Win32 registry APIs.
- **Removed startup network activity.** The app no longer contacts GitHub at launch. "Check for updates" in Settings is manual-only; the automatic-check setting and startup toast were removed.
- **Removed startup file deletion.** Purge Bin retention no longer prunes at app start. Expired items are deleted only by an explicit "Remove expired" action on the Purge Bin page (with confirmation).
- **Lightweight launch monitoring.** The persistent sampler splits into a light mode (Smart Care: CPU, memory, disks only — no process handles, network refresh or DXGI enumeration) and a full mode (Performance: process list, network, GPU). Launching the app and viewing Smart Care no longer enumerates all processes or loads GPU adapters.
- **Explicit confirmation for Smart Care cleanup.** "Clean safe junk" now opens a confirmation dialog before moving anything; every file-moving, registry-deleting and purge action is confirmed.
- **Proper Windows binary metadata.** Bundle publisher, copyright, category, short/long description, homepage and license are embedded in the built executables and installer.
- Native registry backups now use a typed JSON format (`%APPDATA%\PC-Cleaner\Backups\registry\backup-<ts>\backup-N.json` + `manifest.json`) with hex-encoded raw values and type codes; restore validates hive/path roots and recreates keys/values natively. Legacy v0.2.0 `.reg` backups are listed but reported as not restorable in this format.
- Added tests for registry backup serialization, allowed key roots, version comparison and existing safety logic.
- **Hardened registry/safety validation:** registry cleanup paths must be component-aligned strictly below a known scan root (a root itself or a sibling like `...\RunSomething` is rejected), value deletion is only allowed on exact Run roots, and admin-required cleanup commands now re-check actual process elevation server-side instead of trusting the frontend `isAdmin` flag.
- Leftover scanning now reads Program Files locations from the environment instead of hard-coding `C:\`.

### Changed

- Settings → About update row now explains that no background network checks run and the manual check uses Windows' built-in HTTP client.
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
- **Monitor CPU readings and overhead** — replaced per-call `Monitor::new()` with a persistent sampler thread that only samples while a live view is active.
- **Startup no longer blocks or pegs CPU** — scans run lazily per page with progress and cancellation; heavy directory walks are cancellable.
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
