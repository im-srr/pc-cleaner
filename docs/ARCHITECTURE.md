# Architecture

PC Cleaner is a two-layer Tauri v2 application:

- **Frontend** (`src/`) — Svelte 5 + TypeScript single-page UI. It has no direct system access; every privileged operation goes through Tauri commands.
- **Backend** (`src-tauri/`) — Rust crate compiled to the native Windows binary. It owns all file-system, registry and system-monitoring work.

## Startup flow

1. `src/main.ts` mounts `App.svelte` into `#app` with Svelte 5's `mount()`.
2. `onMount` fetches system stats (`get_system_stats` + `get_top_processes`) and starts a 2-second refresh loop, and loads the Purge Bin list.
3. Heavy scans (junk, leftovers, registry) run lazily when their tab is first opened or when the user clicks **Scan**.

## Backend modules

| Module | Responsibility |
|---|---|
| `lib.rs` | Registers the Tauri commands and the app builder. |
| `system.rs` | `Monitor` wrapping `sysinfo` (CPU, memory, disks, network, processes) and DXGI adapter enumeration for GPU info; detects elevation via the process token. |
| `cleanup.rs` | Junk category discovery (`scan()`), size accounting with `walkdir`, safe-path validation and cleanup via move-to-Purge-Bin. |
| `leftovers.rs` | Lists installed applications from the registry, builds a token set from app names/publishers, scans common directories for unmatched folders. |
| `registry.rs` | Scans uninstall entries, `Run` values and `App Paths`; deletes entries only under known roots after exporting a `.reg` backup with `reg export`. |
| `purge_bin.rs` | Lists, restores and permanently empties items stored in `%LOCALAPPDATA%\PC-Cleaner\PurgeBin`. |
| `models.rs` | `serde` structs shared with the frontend (serialized as camelCase). |

## Data & safety storage

- **Purge Bin:** `%LOCALAPPDATA%\PC-Cleaner\PurgeBin\` — cleaned files/folders are moved here with a timestamp prefix so they can be restored.
- **Registry backups:** `%APPDATA%\PC-Cleaner\Backups\registry-<timestamp>\backup-N.reg`.

## Request flow

Frontend calls `invoke('command_name', { ...args })` from `@tauri-apps/api/core`. Tauri maps camelCase JS keys to snake_case Rust parameters and returns JSON-serialized structs. Long-running scans are synchronous Rust functions executed inside async commands; the UI shows a loading state and disables buttons while they run.

## Security model

- All cleanup paths are canonicalized and checked against a protected-root list before moving.
- Leftover deletions must be direct children of the known scan roots.
- Registry cleanup only accepts keys under the three scan root families and writes a backup before any deletion.
- Admin-only items are rejected in the backend if the process is not elevated, not just hidden in the UI.

## Configuration

- `src-tauri/tauri.conf.json` sets `frontendDist` to `../dist`, `devUrl` to `http://localhost:8080`, the window title/size, app CSP and bundle targets.
- `vite.config.ts` serves the dev server on port 8080 and ignores `src-tauri` for HMR.
- `src-tauri/capabilities/default.json` grants only `core:default` permissions to the main window.

## Build & release

`npm run tauri build` runs the Vite production build, compiles the Rust release profile (`lto = true`, `codegen-units = 1`, `strip = true`), embeds `dist/` into the binary, and produces NSIS and MSI installers under `src-tauri/target/release/bundle/`. The GitHub **Release** workflow does the same on `v*` tags.
