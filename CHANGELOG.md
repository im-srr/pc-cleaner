# Changelog

All notable changes to PC Cleaner are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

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
