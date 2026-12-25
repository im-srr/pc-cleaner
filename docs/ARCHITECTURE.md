# Architecture (v0.2.1)

PC Cleaner is a two-layer Tauri v2 application:

- **Frontend** (`src/`) — Svelte 5 + TypeScript UI, no direct OS access; every privileged operation goes through a typed Tauri command wrapper (`src/lib/api.ts`).
- **Backend** (`src-tauri/`) — Rust crate compiled to the native Windows binary. It owns file-system, registry, monitoring and safety logic.

## Startup flow

1. `src/main.ts` imports the Ink & Azur token/base CSS and mounts `App.svelte` with Svelte 5 `mount()`.
2. `App.svelte` initializes settings (`settings.init()`) and the job event listener (`jobs.init()`), reads administrative status, and reveals the shell.
3. No outbound network request is made at startup (update checks are manual only). Nothing is deleted at startup; Purge Bin retention pruning is an explicit "Remove expired" action.
4. A `$effect` keeps the monitor sampler active only while Smart Care or Performance is open. Smart Care requests **light** sampling (CPU/RAM/disks only, no process/GPU/network enumeration); Performance requests **full** sampling.
5. Pages are mounted lazily by navigation (scans run when a page is opened or when **Scan** is clicked). Every destructive action goes through a confirmation dialog.

## Backend modules (`src-tauri/src/`)

| Module | Responsibility |
|---|---|
| `lib.rs` | Tauri builder, `AppState { jobs, monitor }`, command registration, manual update check, Shell openers, settings load. No startup pruning or network calls. |
| `jobs.rs` | `JobManager` (per-job `AtomicBool` cancel flags) and `Progress` emitter. Emits `job://progress` events throttled to ~12/s with `{ jobId, phase, current, total, bytes, message }`. |
| `settings.rs` | `AppSettings` serde struct with defaults + `sanitize()`. Atomic save to `%APPDATA%\PC-Cleaner\settings.json`. |
| `activity.rs` | Append-only JSONL at `%APPDATA%\PC-Cleaner\activity.jsonl`, capped at 500 entries; `append`, `list`, `clear`, `trim_if_needed`. |
| `admin.rs` | `is_elevated()` via process token; `restart_elevated()` using `ShellExecuteExW "runas"` then exit; `shell_open()` uses `ShellExecuteExW "open"` for URLs/folders (no cmd.exe). |
| `profile.rs` | Detects RAM, cores and system disk kind (sysinfo `DiskKind`) → effective profile `low` / `balanced` / `full`; respects the user override in settings. |
| `system.rs` | `MonitorService` — a single persistent sampler thread with a condvar wake. **Light mode** (Smart Care): refreshes only CPU, memory and disks with no process handles, network list or DXGI. **Full mode** (Performance): lazily loads networks/GPU list and refreshes the process list. Holds cached `SystemStats` + processes; no per-call Monitor creation. |
| `updates.rs` | Manual update check via **Windows WinHTTP** (`WinHttpOpen` → `WinHttpConnect` → HEAD `/releases/latest` → read `Location` header). No `curl.exe` or other child process; no startup request. Parses the version tag and compares semver triples. |
| `cleanup.rs` | Categorized junk scanning with cancellation + progress, safe-target validation per category, Purge Bin v2 moves, Recycle Bin empty via Shell API. Respects excluded folders. |
| `leftovers.rs` | Registry installed-app enumeration; leftover folder scan with progress/cancel and system-folder stoplist; cleanup validates root parent + exclusion + reparse points. |
| `registry.rs` | Scans uninstall entries, Run values (specific whitelist values only), App Paths. Clean validates scan-root membership and exports native JSON backups via `core/backup`. |
| `core/paths.rs` | Safety: protected root list, path normalization (case-insensitive, component-aware), reparse-point detection, symlink-resolving `validate_allowed_target(path, allowed_root)`, thread-local excluded folders loaded from settings. |
| `core/purge_bin.rs` | **Purge Bin v2**: `%LOCALAPPDATA%\PC-Cleaner\PurgeBin\{index.json, items/<id>/payload}`. Entries record original name/path, type, bytes, timestamp, category, source. Handles cross-volume copy fallback, conflict-safe restore, permanent delete, empty, retention prune, and legacy file migration. |
| `core/backup.rs` | Pure-Rust native registry backups under `%APPDATA%\PC-Cleaner\Backups\registry\backup-<ts>` (`manifest.json` + `backup-N.json`). Reads key trees with winreg `get_raw_value` (hex-encoded bytes + type code) and restores by recreating keys/values with `create_subkey`/`set_raw_value` — no `reg.exe`/`reg import`/`reg export`. Only roots under the Registry Cleaner scan list may be backed up or restored; legacy v0.2.0 `.reg` backups are reported as not restorable natively. |
| `core/mod.rs` | `now_unix_secs`. No hidden-command helpers — the runtime never spawns console processes. |

## Job & progress protocol

1. Frontend creates a job id (`newJobId()`), calls `jobs.start(jobId, phase)` and invokes a command with that id.
2. Backend registers the job (`JobManager::register`), runs the blocking scan/clean on `tauri::async_runtime::spawn_blocking`, passes `Progress` into the loop, and emits `job://progress` throttled events.
3. Cancelling calls `job_cancel(jobId)` which flips the token; loops return partial results with `cancelled: true` (or `CleanReport.cancelled`) within one loop iteration.
4. Commands finish by removing the job; scans return `JobResult<T> { data, cancelled }`.

## Elevation model

- No `requireAdministrator` manifest: monitoring, scanning and user-file cleaning work as a standard user.
- Admin-required commands (`clean_cleanup` items with `requiresAdmin`, `clean_registry` HKLM items, future HKLM edits, backup restore) fail with a clear error; the UI shows an inline "Restart as administrator" banner/button that calls `restart_elevated`.
- `shell:startup` etc. will be handled in later phases.

## Safety model

- **Allowlist roots** per cleanup category (`temp`, browser cache leaf dirs, Windows Update download dir, crash/shader cache dirs). A target must be strictly inside one of its category's roots; equal to the root is rejected.
- **Protected roots** (drive roots, Windows, System32, SysWOW64, WinSxS, Program Files, ProgramData, AppData, TEMP, user profile) are rejected as exact targets; descendants are permitted only through the allowlist root rules.
- **Reparse points/symlinks**: refused as targets; never followed during `walkdir` scans or Purge Bin copies.
- **Exclusions**: thread-local list from settings; skipped in scan and refused in clean for cleanup and leftovers.
- **Server-side re-validation**: clean commands receive item paths from the frontend but re-check every root/category/admin/exclusion rule before moving anything.
- **Registry**: only keys under the known Uninstall/Run/App Paths roots can be deleted; every target is backed up as a native typed JSON snapshot before the first deletion of that key; failure to back up skips the deletion. Restores only allow the same roots and recreate keys/values directly through Win32 registry APIs.
- **No permanent delete** outside the Purge Bin (Recycle Bin empty is the one explicit Shell operation).

## Storage layout

```
%LOCALAPPDATA%\PC-Cleaner\
  PurgeBin\index.json
  PurgeBin\items\<uuid>\payload
%APPDATA%\PC-Cleaner\
  settings.json
  activity.jsonl
  Backups\registry\backup-<timestamp>\manifest.json + backup-N.json
  (future) Tweaks\state.json
```

## Frontend structure

```
src/
  App.svelte              shell: sidebar with measured sliding indicator, status bar,
                          keyed page transitions, update toast, monitor-active effect
  main.ts                 imports tokens.css + base.css, mount(App)
  styles/tokens.css       Ink & Azur tokens, dark/light themes, @font-face
  styles/base.css         reset, focus-visible, scrollbars, reduced-motion override
  lib/
    api.ts                typed invoke wrappers (camelCase args)
    types.ts              camelCase mirrors of Rust serde models
    format.ts             byte/rate/date formatting
    stores/
      settings.svelte.ts  settings + profile; applies data-theme/motion/profile to <html>
      jobs.svelte.ts      job://progress listener + active progress map
      toasts.svelte.ts    toast queue with timeouts + optional action
    ui/                   AppShell pieces + Button, Card, Badge, Checkbox, SegmentedControl,
                          ProgressRing/Bar, JobProgress, StatTile, Dialog, EmptyState,
                          SearchInput, ToastStack, Icon, Toggle, PageHeader
    pages/
      SmartCare.svelte    bento dashboard, scan-all orchestration, safe-junk clean
      Cleanup.svelte      category/item selection, confirm dialog, action bar
      Applications.svelte installed apps table + Leftover Finder tab
      Performance.svelte  live tiles, per-core CPU, memory, disks, GPU/network, processes
      Registry.svelte     grouped issues, admin-aware fix, backups tab + restore
      PurgeBin.svelte     entries, restore single/selected, permanent delete, empty all
      Activity.svelte     local timeline, clear history
      Settings.svelte     theme, motion, profile, retention, exclusions, admin, about/updates
```

## Themes & motion

`settings.apply()` sets `document.documentElement.dataset.theme` (`dark`/`light` resolved from `system` + `prefers-color-scheme`) and `data-motion` (`reduced` when OS reduce-motion or setting is on). `base.css` enforces an instant/no-animation fallback for `[data-motion='reduced']`; `[data-profile='low']` disables `.decorative` loops.

## Commands (v0.2.1)

`scan_cleanup(jobId)`, `clean_cleanup(items, isAdmin, jobId)`, `scan_leftovers(jobId)`, `clean_leftovers(items, jobId)`, `scan_registry(jobId)`, `clean_registry(items, isAdmin)`, `list_installed_apps()`, `get_system_stats()`, `get_top_processes(limit)`, `monitor_set_active(active, intervalMs?, full?)`, `job_cancel(jobId)`, `list_purge_bin()`, `restore_purge_bin(entryId)`, `delete_purge_bin_entry(entryId)`, `empty_purge_bin()`, `prune_purge_bin()`, `get_settings()`, `set_settings(settings)`, `profile_detect()`, `list_activity(limit?)`, `clear_activity()`, `restart_elevated()`, `list_registry_backups()`, `restore_registry_backup(id)`, `admin_status()`, `check_updates()`, `open_releases()`, `open_data_folder()`.

## Antivirus hardening (v0.2.1)

The runtime spawns **no console child processes** and performs no network or file-mutating activity at startup:

- No `cmd /C start`, no hidden `curl.exe`, no `reg.exe export/import`, no PowerShell.
- Opening URLs/folders → `admin::shell_open` (`ShellExecuteExW` with the `open` verb).
- Update check → native WinHTTP in `updates.rs` (manual button only).
- Registry backup/restore → pure-Rust Win32 registry APIs in `core/backup.rs`.
- Startup → settings read only; no update fetch, no Purge Bin pruning thread, no automatic scan.
- Monitor → light mode on launch/Smart Care; process list, network refresh and DXGI GPU enumeration only in full mode while Performance is open.
- WebView2 → launched with background networking, component updates, sync and domain reliability disabled so the runtime does not contact Microsoft services at launch.
- Clean actions move files only after an explicit confirmation dialog.
- Bundle metadata (`publisher`, `copyright`, `category`, descriptions, homepage, MIT license) is embedded in the Windows binaries for proper identification.

Remaining limitation: installers are not Authenticode-signed. Heuristic engines can still flag any unsigned utility; a code-signing certificate plus vendor false-positive reports are the definitive fix.

## Configuration

- `src-tauri/tauri.conf.json`: `frontendDist ../dist`, `devUrl http://localhost:8080`, window 1080×700 (min 940×620), CSP, bundle targets (all), publisher/copyright/license metadata, version 0.2.1. `additionalBrowserArgs` disables WebView2 background networking/component updates/sync/domain reliability (keeping wry's default `msWebOOUI`, `msPdfOOUI`, `msSmartScreenProtection` disables).
- `vite.config.ts`: port 8080, host 127.0.0.1, `__APP_VERSION__` define, esbuild minify, ignores `src-tauri`.
- `src-tauri/capabilities/default.json`: `core:default` for main window.

## Build & release

`npm run tauri build` → Vite production build → Rust release profile (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`) → embedded frontend → NSIS + MSI installers in `src-tauri/target/release/bundle/`. Pushing a `v*` tag triggers `.github/workflows/release.yml`, which builds on `windows-latest` and creates a draft GitHub Release with both installers attached (published manually or via `gh release edit --draft=false`).

## Update mechanism

- **v0.2.1:** `check_updates` is manual-only (Settings → About). `updates.rs` uses WinHTTP with a 6 s timeout: HEAD `https://github.com/im-srr/pc-cleaner/releases/latest`, reads the `Location` response header, validates it starts with `https://github.com/`, extracts the version tag and compares semver triples against `CARGO_PKG_VERSION`. No download, no child process, no startup request.
- **Future (v0.6):** Tauri updater plugin, minisign-signed installers, `latest.json`, Notify/Auto/Off modes.
