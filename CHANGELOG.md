# Changelog

All notable changes to PC Cleaner are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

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
