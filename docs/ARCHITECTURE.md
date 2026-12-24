# Architecture (v0.2.0)

PC Cleaner is a two-layer Tauri v2 application:

- **Frontend** (`src/`) — Svelte 5 + TypeScript UI, no direct OS access; every privileged operation goes through a typed Tauri command wrapper (`src/lib/api.ts`).
- **Backend** (`src-tauri/`) — Rust crate compiled to the native Windows binary. It owns file-system, registry, monitoring and safety logic.

## Startup flow

1. `src/main.ts` imports the Ink & Azur token/base CSS and mounts `App.svelte` with Svelte 5 `mount()`.
2. `App.svelte` initializes settings (`settings.init()`) and the job event listener (`jobs.init()`), reads administrative status, and reveals the shell.
3. If enabled, one lightweight `check_updates` request runs in the background and shows a toast if a newer GitHub Release exists.
4. A small `$effect` keeps the monitor sampler active only while Smart Care or Performance is open; sampling stops otherwise.
5. Pages are mounted lazily by navigation (scans run when a page is opened or when **Scan** is clicked).

## Backend modules (`src-tauri/src/`)

| Module | Responsibility |
|---|---|
| `lib.rs` | Tauri builder, `AppState { jobs, monitor }`, command registration, update check, URL/data-folder openers, startup Purge Bin prune. |
| `jobs.rs` | `JobManager` (per-job `AtomicBool` cancel flags) and `Progress` emitter. Emits `job://progress` events throttled to ~12/s with `{ jobId, phase, current, total, bytes, message }`. |
| `settings.rs` | `AppSettings` serde struct with defaults + `sanitize()`. Atomic save to `%APPDATA%\PC-Cleaner\settings.json`. |
| `activity.rs` | Append-only JSONL at `%APPDATA%\PC-Cleaner\activity.jsonl`, capped at 500 entries; `append`, `list`, `clear`, `trim_if_needed`. |
| `admin.rs` | `is_elevated()` via process token; `restart_elevated()` using `ShellExecuteExW "runas"` then exit. |
| `profile.rs` | Detects RAM, cores and system disk kind (sysinfo `DiskKind`) → effective profile `low` / `balanced` / `full`; respects the user override in settings. |
| `system.rs` | `MonitorService` — a single persistent sampler thread with a condvar wake. Holds `System`, `Disks`, `Networks`, GPU list (DXGI), and caches the latest `SystemStats` + process list. No per-call Monitor creation. |
| `cleanup.rs` | Categorized junk scanning with cancellation + progress, safe-target validation per category, Purge Bin v2 moves, Recycle Bin empty via Shell API. Respects excluded folders. |
| `leftovers.rs` | Registry installed-app enumeration; leftover folder scan with progress/cancel and system-folder stoplist; cleanup validates root parent + exclusion + reparse points. |
| `registry.rs` | Scans uninstall entries, Run values (specific whitelist values only), App Paths. Clean validates scan-root membership and exports `.reg` backups via `core/backup`. |
| `core/paths.rs` | Safety: protected root list, path normalization (case-insensitive, component-aware), reparse-point detection, symlink-resolving `validate_allowed_target(path, allowed_root)`, thread-local excluded folders loaded from settings. |
| `core/purge_bin.rs` | **Purge Bin v2**: `%LOCALAPPDATA%\PC-Cleaner\PurgeBin\{index.json, items/<id>/payload}`. Entries record original name/path, type, bytes, timestamp, category, source. Handles cross-volume copy fallback, conflict-safe restore, permanent delete, empty, retention prune, and legacy file migration. |
| `core/backup.rs` | Registry backup folders under `%APPDATA%\PC-Cleaner\Backups\registry\backup-<ts>` with `manifest.json` (`target`, `file`). `reg export` / `reg import` run through a hidden `Command` (`CREATE_NO_WINDOW`). Lists and restores validated backups. |
| `core/mod.rs` | Hidden command helper + `now_unix_secs`. |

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
- **Registry**: only keys under the known Uninstall/Run/App Paths roots can be deleted; every target is exported to a `.reg` backup before the first deletion of that key; failure to back up skips the deletion.
- **No permanent delete** outside the Purge Bin (Recycle Bin empty is the one explicit Shell operation).

## Storage layout

```
%LOCALAPPDATA%\PC-Cleaner\
  PurgeBin\index.json
  PurgeBin\items\<uuid>\payload
%APPDATA%\PC-Cleaner\
  settings.json
  activity.jsonl
  Backups\registry\backup-<timestamp>\manifest.json + backup-N.reg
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

## Commands (v0.2.0)

`scan_cleanup(jobId)`, `clean_cleanup(items, isAdmin, jobId)`, `scan_leftovers(jobId)`, `clean_leftovers(items, jobId)`, `scan_registry(jobId)`, `clean_registry(items, isAdmin)`, `list_installed_apps()`, `get_system_stats()`, `get_top_processes(limit)`, `monitor_set_active(active, intervalMs?)`, `job_cancel(jobId)`, `list_purge_bin()`, `restore_purge_bin(entryId)`, `delete_purge_bin_entry(entryId)`, `empty_purge_bin()`, `prune_purge_bin()`, `get_settings()`, `set_settings(settings)`, `profile_detect()`, `list_activity(limit?)`, `clear_activity()`, `restart_elevated()`, `list_registry_backups()`, `restore_registry_backup(id)`, `admin_status()`, `check_updates()`, `open_releases()`, `open_data_folder()`.

## Configuration

- `src-tauri/tauri.conf.json`: `frontendDist ../dist`, `devUrl http://localhost:8080`, window title/size, CSP, bundle targets (all), version 0.2.0.
- `vite.config.ts`: port 8080, host 127.0.0.1, `__APP_VERSION__` define, esbuild minify, ignores `src-tauri`.
- `src-tauri/capabilities/default.json`: `core:default` for main window.

## Build & release

`npm run tauri build` → Vite production build → Rust release profile (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`) → embedded frontend → NSIS + MSI installers in `src-tauri/target/release/bundle/`. Pushing a `v*` tag triggers `.github/workflows/release.yml`, which builds on `windows-latest` and creates a draft GitHub Release with both installers attached (published manually or via `gh release edit --draft=false`).

## Update mechanism

- **v0.2:** `check_updates` runs `curl.exe -sI -L -o NUL -w "%{url_effective}"` against `.../releases/latest` with a 6 s timeout, extracts the version from the redirect URL and compares semver triples against `CARGO_PKG_VERSION`. No download. Settings shows the result; startup check is silent on failure and shows a toast with a **View release** action when newer. Disable via Settings.
- **Future (v0.6):** Tauri updater plugin, minisign-signed installers, `latest.json`, Notify/Auto/Off modes.
