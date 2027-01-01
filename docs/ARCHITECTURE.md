# Architecture (v0.10.x)

Revive PC Cleaner is a two-layer Tauri v2 application:

- **Frontend** (`src/`) — Svelte 5 + TypeScript UI, no direct OS access; every privileged operation goes through a typed Tauri command wrapper (`src/lib/api.ts`), plus the official Tauri updater/process JS plugins for the signed update flow.
- **Backend** (`src-tauri/`) — Rust crate compiled to the native Windows binary. It owns file-system, registry, monitoring, updater, taskbar overlay and safety logic.

## Startup flow

1. `src/main.ts` imports the Ink & Azur token/base CSS and mounts `App.svelte` with Svelte 5 `mount()`.
2. `App.svelte` initializes settings (`settings.init()`) and the job event listener (`jobs.init()`), reads administrative status, and reveals the shell. A window `keydown` listener maps **Ctrl+1 … Ctrl+9** to the sidebar pages in `NAV` order (ignored while typing in inputs/textareas/selects or while a modal dialog is open).
3. Nothing is scanned or deleted at startup; Purge Bin retention pruning is an explicit "Remove expired" action. The taskbar overlay starts only when enabled in stored settings. Since v0.9.0 a background GitHub check runs shortly after launch and every six hours for update notifications, and release download totals are fetched/cached for ten minutes (native WinHTTP); updates never install without explicit confirmation.
4. A `$effect` keeps the monitor sampler active only while Smart Care or Performance is open. Smart Care requests **light** sampling (CPU/RAM/disks only, no process/GPU/network enumeration); Performance requests **full** sampling.
5. Pages are mounted lazily by navigation (scans run when a page is opened or when **Scan** is clicked). Every destructive action goes through a confirmation dialog.
6. Tauri plugins registered in `lib.rs`: `tauri-plugin-single-instance` (a second launch focuses the existing window and exits), `tauri-plugin-log` (debug builds), `tauri-plugin-updater` (signed updates, config from `plugins.updater`) and `tauri-plugin-process` (`relaunch` after install).

## Backend modules (`src-tauri/src/`)

| Module | Responsibility |
|---|---|
| `lib.rs` | Tauri builder with single-instance/updater/process plugins, `AppState { jobs, monitor, taskbar }`, command registration, settings/monitor/taskbar wiring, update-notification thread, Shell openers. No startup pruning or automatic scans. |
| `jobs.rs` | `JobManager` (per-job `AtomicBool` cancel flags) and `Progress` emitter. Emits `job://progress` events throttled to ~12/s with `{ jobId, phase, current, total, bytes, message }`. |
| `settings.rs` | `AppSettings` serde struct (incl. taskbar monitor fields) with defaults + `sanitize()`. Atomic save to `%APPDATA%\Revive PC Cleaner\settings.json`. `export_settings` writes timestamped snapshots to `%APPDATA%\Revive PC Cleaner\exports\settings-YYYYMMDD-HHMMSS.json`; `import_settings(path)` validates the path is a `.json` file directly inside that exports folder (traversal/reparse/protected checks, 512 KB cap), parses + sanitizes and saves it. |
| `activity.rs` | Append-only JSONL at `%APPDATA%\Revive PC Cleaner\activity.jsonl`, capped at 500 entries; `append`, `list`, `clear`, `trim_if_needed`. |
| `admin.rs` | `is_elevated()` via process token; `restart_elevated()` using `ShellExecuteExW "runas"` then exit; `shell_open()` uses `ShellExecuteExW "open"` for URLs/folders (no cmd.exe). |
| `profile.rs` | Detects RAM, cores and system disk kind (sysinfo `DiskKind`) → effective profile `low` / `balanced` / `full`; respects the user override in settings. |
| `system.rs` | `MonitorService` — a single persistent sampler thread with a condvar wake. **Light mode** (Smart Care): refreshes only CPU, memory and disks with no process handles, network list or DXGI. **Full mode** (Performance): lazily loads networks/GPU list and refreshes the process list. Holds cached `SystemStats` + processes; no per-call Monitor creation. |
| `updates.rs` | GitHub release checks/stats via **Windows WinHTTP** (`WinHttpOpen`/`WinHttpConnect`): background update availability + total download counts (cached 10 min), manual fallback release check, and `probe_asset_size(url)` (strict allowlist of `https://github.com/im-srr/revive-pc-cleaner/releases/download/` URLs). No `curl.exe` or other child process. |
| `apps.rs` | Deep uninstaller + targeted leftover scan. `uninstall(hive, keyPath)` resolves the registry entry server-side, validates it is an Uninstall root, launches the app's own uninstaller visibly (the one allowed visible child process), waits for exit; `scan_leftovers_for_app` computes `High` / `Medium` / `Low` confidence matches excluding remaining installed apps. |
| `startup.rs` | Startup Manager: enumerates Run/RunOnce (HKLM/HKCU/WOW6432) + Startup folders with `StartupApproved` state; validated toggles, native registry backup before removal, Startup folder shortcuts moved to the Purge Bin, validated open-location, admin gating for HKLM. |
| `store_apps.rs` | Native WinRT `PackageManager::FindPackages` / `RemovePackageAsync` (COM initialized on worker threads) for Store/Appx listing and per-user removal. Curated allowlist of 16 optional inbox apps (never Start/Search/Photos/Store/Defender/runtime packages); `remove_bloatware` validates against the catalog and installed state. |
| `clutter.rs` | Clutter scans: large files (≥50 MB, user profile, depth-limited, skips AppData/system/reparse points), dev caches (npm/Yarn/pnpm/pip/VS Code/Cargo/Gradle/NuGet) + bounded `node_modules`, old installers in Downloads, empty folders (depth 5), duplicate finder (size → 64 KB prefix → full hash) and Space Lens folder analysis. Delete validates against category roots, exclusions and reparse points and moves to the Purge Bin. |
| `tweaks.rs` | Curated 10-tweak workspace (power plan, visual effects, file extensions, advertising ID, tailored experiences, suggested content, feedback frequency, telemetry policy, DiagTrack, SysMain). Saves original state in `%APPDATA%\Revive PC Cleaner\Tweaks\state.json` before applying; native Windows/registry/power APIs only; individual revert + `revert_all_tweaks`; admin checks server-side. |
| `taskbar.rs` | Optional native taskbar resource monitor: dedicated worker thread owns a layered, topmost, non-activating tool window painted with GDI into a premultiplied-alpha DIB via `UpdateLayeredWindow`. No extra WebView/child process. Transparent background, Segoe UI text in fixed-width columns (rate/percent values right-aligned; width independent of digits), formats network/CPU/GPU/mem/disk (`0.00 KB/s`, `4 %`), supports click-through, per-metric toggles, 1/2/5 s refresh, places in the tray-free area or floats above the taskbar fallback. `configure(&settings)` starts/updates/stops it; `stop()` on exit. With the monitor enabled, closing the main window hides it to the system tray instead of exiting, so the same process keeps drawing the overlay. |
| `cleanup.rs` | Categorized junk scanning with cancellation + progress, safe-target validation per category, Purge Bin v2 moves, Recycle Bin empty via Shell API. Includes Delivery Optimization caches, WER/CBS logs and Recent Items & Jump Lists. Respects excluded folders; skips files held open by other processes (DELETE-access probe) and skips running browser caches marked Review. |
| `leftovers.rs` | Registry installed-app enumeration (install date, age months, unused hint, hive/key path/admin flag); leftover folder scan with progress/cancel and system-folder stoplist; cleanup validates root parent + exclusion + reparse points. |
| `registry.rs` | Scans uninstall entries, Run values (specific whitelist values only), App Paths. Clean validates scan-root membership and exports native JSON backups via `core/backup`. |
| `core/paths.rs` | Safety: protected root list, path normalization (case-insensitive, component-aware), reparse-point detection, symlink-resolving `validate_allowed_target(path, allowed_root)`, thread-local excluded folders loaded from settings. |
| `core/purge_bin.rs` | **Purge Bin v2**: `%LOCALAPPDATA%\Revive PC Cleaner\PurgeBin\{index.json, items/<id>/payload}`. Entries record original name/path, type, bytes, timestamp, category, source. Handles cross-volume copy fallback, conflict-safe restore, permanent delete, empty, retention prune, and legacy file migration. **Reconciliation on load:** `load()` deletes `items/<id>` folders not referenced by any index entry and prunes index entries whose item folder is missing (invalid/non-UUID-safe ids are dropped). `empty_all()` and `delete_entry()` keep entries when `remove_dir_all` fails, `prune_older_than()` keeps failed entries, and migrated legacy entries are saved so they survive reconciliation. |
| `core/backup.rs` | Pure-Rust native registry backups under `%APPDATA%\Revive PC Cleaner\Backups\registry\backup-<ts>` (`manifest.json` + `backup-N.json`). Reads key trees with winreg `get_raw_value` (hex-encoded bytes + type code) and restores by recreating keys/values with `create_subkey`/`set_raw_value` — no `reg.exe`/`reg import`/`reg export`. Only roots under the Registry Cleaner scan list may be backed up or restored; legacy v0.2.0 `.reg` backups are reported as not restorable natively. |
| `core/pdh.rs` | Minimal native PDH sampler for the taskbar overlay (GPU Engine + PhysicalDisk counters). Missing counters stay `None` and render as `--`. No WMI or child processes. |
| `core/mod.rs` | `now_unix_secs`. No hidden-command helpers — the runtime never spawns console processes. |

## Job & progress protocol

1. Frontend creates a job id (`newJobId()`), calls `jobs.start(jobId, phase)` and invokes a command with that id.
2. Backend registers the job (`JobManager::register`), runs the blocking scan/clean on `tauri::async_runtime::spawn_blocking`, passes `Progress` into the loop, and emits `job://progress` throttled events.
3. Cancelling calls `job_cancel(jobId)` which flips the token; loops return partial results with `cancelled: true` (or `CleanReport.cancelled`) within one loop iteration.
4. Commands finish by removing the job; scans return `JobResult<T> { data, cancelled }`.

## Elevation model

- No `requireAdministrator` manifest; since v0.9.0 a normal launch requests elevation directly via `ShellExecuteExW "runas"` and exits the original process. The quiet `--startup` logon launch stays non-elevated so logon is not blocked by UAC.
- Admin-required commands (`clean_cleanup` items with `requiresAdmin`, HKLM cleanup/registry/startup/tweak actions, backup restore) still re-check real process elevation server-side and fail with a clear error; the UI also offers "Restart as administrator" (`restart_elevated`).
- Store app removal is per-user (reinstallable from Microsoft Store); System32 process stop is disabled and refused server-side.

## Safety model

- **Allowlist roots** per cleanup category (`temp`, browser cache leaf dirs, Windows Update/Delivery Optimization dirs, WER/CBS log roots, Recent/Jump Lists roots, crash/shader cache dirs). A target must be strictly inside one of its category's roots; equal to the root is rejected.
- **Protected roots** (drive roots, Windows, System32, SysWOW64, WinSxS, Program Files, ProgramData, AppData, TEMP, user profile) are rejected as exact targets; descendants are permitted only through the allowlist root rules.
- **Reparse points/symlinks**: refused as targets; never followed during `walkdir` scans or Purge Bin copies.
- **Exclusions**: thread-local list from settings; skipped in scan and refused in clean for cleanup, leftovers and clutter.
- **Server-side re-validation**: clean/delete commands receive item paths from the frontend but re-check every root/category/admin/exclusion rule before moving anything.
- **Clutter / duplicates / Space Lens**: scans are bounded (depth/entry caps), skip system/AppData/build dirs and reparse points; delete re-validates each path against category roots and moves to the Purge Bin.
- **Registry**: only keys under the known Uninstall/Run/App Paths roots can be deleted; every target is backed up as a native typed JSON snapshot before the first deletion of that key; failure to back up skips the deletion. Restores only allow the same roots and recreate keys/values directly through Win32 registry APIs.
- **Startup**: items are validated against allowed Run roots/Startup folders; removal backs up the registry key or moves the shortcut to the Purge Bin.
- **Tweaks**: only ids from the curated `TWEAKS` table are accepted; original state is saved before applying and revert restores the saved value (or the Windows default when no state exists).
- **Store apps**: only packages matching the curated 16-app allowlist can be removed; forbidden system apps are excluded and tested.
- **Settings import**: files must exist directly inside `%APPDATA%\Revive PC Cleaner\exports`, be `.json`, ≤512 KB, no traversal/reparse; parsed through `AppSettings` + `sanitize`.
- **No permanent delete** outside the Purge Bin (Recycle Bin empty is the one explicit Shell operation).

## Storage layout

```
%LOCALAPPDATA%\Revive PC Cleaner\
  PurgeBin\index.json
  PurgeBin\items\<uuid>\payload
  Restored\                         # fallback destination for restored legacy entries without an original path
%APPDATA%\Revive PC Cleaner\
  settings.json
  exports\settings-YYYYMMDD-HHMMSS.json
  activity.jsonl
  Backups\registry\backup-<timestamp>\manifest.json + backup-N.json
  Tweaks\state.json
```

The install directory (`%LOCALAPPDATA%\Revive PC Cleaner`) and the local data directory (`%LOCALAPPDATA%\Revive PC Cleaner`) resolve to the same folder on case-insensitive Windows; the NSIS uninstaller removes the app files and keeps the data folders unless the user chooses delete-all.

`PurgeBinStore::load()` reconciles the index with `items/` on every access: unreferenced `items/<uuid>` folders left behind by failed removals are deleted and index entries whose item folder is missing are pruned. A payload removal that fails during **Empty bin**, **Delete**, or **Remove expired** leaves the entry indexed (and shown in the UI with its error) so it is never turned into an invisible orphan.

## Uninstaller hook

`src-tauri/installer-hooks.nsh` is wired through `bundle.windows.nsis.installerHooks` in `tauri.conf.json`; Tauri `!include`s it in the generated `nsis/x64/installer.nsi` and inserts `NSIS_HOOK_POSTUNINSTALL` at the end of `Section Uninstall` (after app files, shortcuts, registry values and Tauri's own `Delete the application data` block).

- **Interactive uninstall:** unless Tauri's **Delete the application data** checkbox (`/DELETEAPPDATA`) is already selected, a `MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2` prompt (default **No**) asks whether to permanently delete all Revive PC Cleaner data. **Yes** runs `RMDir /r "$LOCALAPPDATA\Revive PC Cleaner"` and `RMDir /r "$APPDATA\Revive PC Cleaner"`; **No** keeps data and the Purge Bin so items remain restorable.
- **Non-interactive uninstalls:** `IfSilent` skips the prompt on `/S` (silent) uninstalls and keeps data; `/UPDATE` and `/P` (passive) uninstalls also skip the prompt and keep data.
- **Branding & theme:** `bundle.windows.nsis` sets `installerIcon`/`uninstallerIcon` to `icons/icon.ico` plus `headerImage`, `uninstallerHeaderImage`, and `sidebarImage` from `src-tauri/nsis/assets/*.bmp`; the sidebar/header artwork uses the logo's indigo/violet palette and space-style illustration.
- **Legacy removal:** `NSIS_HOOK_PREINSTALL` runs before the new install: when `%LOCALAPPDATA%\pc-cleaner\uninstall.exe` exists it stops the old process, runs the old uninstaller silently (`/S _?=`), and removes leftover old uninstall registry keys (`HKCU ...\Uninstall\pc-cleaner`, `HKCU Software\Rasel\pc-cleaner`), the old `PC Cleaner` Run value and old shortcuts. Old user data directories are left untouched.
- The hook is plain NSIS (MessageBox / RMDir / nsExec, no PowerShell) and only runs from the installer/uninstaller. The MSI bundle has no custom uninstall prompt and leaves data in place; see README **Uninstall** for manual cleanup.

## Frontend structure

```
src/
  App.svelte              shell: sidebar with measured sliding indicator, status bar,
                          keyed page transitions, Ctrl+1..9 page shortcuts, monitor-active effect
  main.ts                 imports tokens.css + base.css, mount(App)
  styles/tokens.css       Ink & Azur tokens, dark/light themes, @font-face
  styles/base.css         reset, focus-visible, scrollbars, reduced-motion override
  lib/
    api.ts                typed invoke wrappers (camelCase args)
    types.ts              camelCase mirrors of Rust serde models
    format.ts             byte/rate/date formatting
    stores/
      settings.svelte.ts  settings + profile; applies data-theme/motion/profile to <html>; adopt() after import
      jobs.svelte.ts      job://progress listener + active progress map
      toasts.svelte.ts    toast queue with timeouts + optional action
    ui/                   AppShell pieces + Button, Card, Badge, Checkbox, SegmentedControl,
                          ProgressRing/Bar, JobProgress, StatTile, Sparkline, Dialog, EmptyState,
                          SearchInput, ToastStack, Icon, Toggle, PageHeader
    pages/
      SmartCare.svelte    bento dashboard, scan-all orchestration, safe-junk clean
      Cleanup.svelte      category/item selection, confirm dialog, action bar
      Applications.svelte installed apps + deep uninstall/leftover confidence, Leftover Finder,
                          Store & bloatware tab, unused-app badges
      Clutter.svelte      large files, dev caches, old installers, empty folders,
                          duplicates, Space Lens tabs
      Startup.svelte      startup items, validated toggle/remove/open location
      Performance.svelte  live tiles, sparklines, per-core CPU, memory, disks, GPU/network, processes
      Tweaks.svelte       grouped curated tweaks, power plan picker, apply/revert + Restore all
      Registry.svelte     grouped issues, admin-aware fix, backups tab + restore
      PurgeBin.svelte     entries, restore single/selected, permanent delete, empty all
      Activity.svelte     local timeline, clear history
      Settings.svelte     theme, motion, profile, taskbar monitor, retention, exclusions,
                          settings backup/export/import, admin, about + signed updater dialog
```

`Settings.svelte` uses `@tauri-apps/plugin-updater` (`check()`, `Update.downloadAndInstall(progress)`) and `@tauri-apps/plugin-process` (`relaunch()`), calling `probe_update_asset` for the installer size, with the native `check_updates` fallback and Releases link.

## Themes & motion

`settings.apply()` sets `document.documentElement.dataset.theme` (`dark`/`light` resolved from `system` + `prefers-color-scheme`) and `data-motion` (`reduced` when OS reduce-motion or setting is on). `base.css` enforces an instant/no-animation fallback for `[data-motion='reduced']`; `[data-profile='low']` disables `.decorative` loops. Sparklines and the taskbar overlay do not animate; repaint only when values change.

## Commands (v0.6.1)

`scan_cleanup(jobId)`, `clean_cleanup(items, isAdmin, jobId)`, `scan_leftovers(jobId)`, `clean_leftovers(items, jobId)`, `scan_registry(jobId)`, `clean_registry(items, isAdmin)`, `list_installed_apps()`, `uninstall_app(hive, keyPath)`, `scan_leftovers_for_app(request, jobId)`, `list_store_apps()`, `list_bloatware()`, `remove_bloatware(packageName)`, `list_startup()`, `set_startup_enabled(item, enabled)`, `remove_startup(item)`, `open_startup_location(item)`, `scan_clutter(kind, jobId)`, `delete_clutter(items, jobId)`, `scan_duplicates(jobId)`, `analyze_folder(path?)`, `list_tweaks()`, `apply_tweak(id)`, `revert_tweak(id)`, `set_power_plan(plan)`, `revert_all_tweaks()`, `get_system_stats()`, `get_top_processes(limit)`, `monitor_set_active(active, intervalMs?, full?)`, `taskbar_configure(settings)`, `job_cancel(jobId)`, `list_purge_bin()`, `restore_purge_bin(entryId)`, `delete_purge_bin_entry(entryId)`, `empty_purge_bin()`, `prune_purge_bin()`, `get_settings()`, `set_settings(settings)`, `export_settings()`, `import_settings(path)`, `profile_detect()`, `list_activity(limit?)`, `clear_activity()`, `restart_elevated()`, `list_registry_backups()`, `restore_registry_backup(id)`, `admin_status()`, `check_updates()`, `probe_update_asset(url)`, `open_releases()`, `open_data_folder()`.

Updater plugin permissions (`updater:default`) expose `plugin:updater|check`, `download`, `install`, `download_and_install`; process plugin (`process:default`) exposes `plugin:process|exit` and `restart` (relaunch).

## Signed updater

- **Plugins:** `tauri-plugin-single-instance = "2"`, `tauri-plugin-updater = "2"` and `tauri-plugin-process = "2"` are registered before the app state; capabilities grant `updater:default` and `process:default`.
- **Config:** `tauri.conf.json` has `bundle.createUpdaterArtifacts: true` and `plugins.updater = { pubkey: "<minisign public key>", endpoints: ["https://github.com/im-srr/revive-pc-cleaner/releases/latest/download/latest.json"] }`.
- **Keys:** the minisign keypair is generated with `npx tauri signer generate --ci --write-keys <path>`. The private key stays outside the repo (never committed; `.gitignore` excludes `*.key`, `*.key.pub`, `*.pem`, `*.minisign`, `updater-signing-key*`). CI reads `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` from GitHub secrets.
- **Workflow:** `.github/workflows/release.yml` passes both secrets to `tauri-apps/tauri-action@v0`, sets `includeUpdaterJson: true` and `updaterJsonPreferNsis: true`, keeps `releaseDraft: true`, and uploads `latest.json` plus `.sig` files alongside the installers.
- **Client flow:** manual click → `check()` → Update dialog (version, notes, size via `probe_update_asset`, progress via `downloadAndInstall` callback) → signature verified by the plugin against the embedded pubkey → install → `relaunch()`. "Later" closes the update resource. On any plugin error, the app falls back to `check_updates` (native WinHTTP) and the Releases link. Separately, a background WinHTTP check every 6 hours shows a Windows notification once per version and points to Settings → Check for updates.

## Antivirus hardening (v0.2.1, carried into v0.6.0)

The runtime spawns **no hidden console child processes** and does not scan or delete at startup:

- No `cmd /C start`, no hidden `curl.exe`, no `reg.exe export/import`, no PowerShell (Startup Manager, Store/Appx removal and Tweaks use Win32/WinRT/winreg only).
- Opening URLs/folders → `admin::shell_open` (`ShellExecuteExW` with the `open` verb).
- Fallback update check → native WinHTTP in `updates.rs` (manual button only). Signed update uses the Tauri updater plugin (TLS download, minisign verification) only after a manual click + dialog confirmation.
- Registry backup/restore → pure-Rust Win32 registry APIs in `core/backup.rs`.
- Taskbar monitor → in-process Win32 layered window + PDH counters; no helper process or injected code.
- Startup → settings read only; no automatic scan or Purge Bin pruning thread. Background GitHub check runs after ~6 s and every 6 hours only for update notifications/download counts; no update installs without confirmation.
- Monitor → light mode on launch/Smart Care; process list, network refresh and DXGI GPU enumeration only in full mode while Performance is open.
- WebView2 → launched with background networking, component updates, sync and domain reliability disabled so the runtime does not contact Microsoft services at launch.
- Clean actions move files only after an explicit confirmation dialog.
- Bundle metadata (`publisher`, `copyright`, `category`, descriptions, homepage, MIT license) is embedded in the Windows binaries for proper identification.
- The only child processes are explicit visible launches: the app's own uninstaller from Applications (after confirmation) and the signed updater installer after **Download & install**.

Remaining limitation: installers are not Authenticode-signed (the updater uses minisign signatures, not Authenticode). Heuristic engines can still flag any unsigned utility; a code-signing certificate plus vendor false-positive reports are the definitive fix.

## Configuration

- `src-tauri/tauri.conf.json`: `frontendDist ../dist`, `devUrl http://localhost:8080`, window 1080×700 (min 940×620), CSP, bundle targets (all), `createUpdaterArtifacts: true`, product name "Revive PC Cleaner" with binary `revive-pc-cleaner`, identifier `com.rasel.revive-pc-cleaner`, publisher/copyright/license metadata, version 0.10.x, `bundle.windows.nsis.installerHooks: "installer-hooks.nsh"` (uninstaller keep/delete-all data prompt + silent-skip), `plugins.updater` (minisign public key + `latest.json` endpoint). `additionalBrowserArgs` disables WebView2 background networking/component updates/sync/domain reliability (keeping wry's default `msWebOOUI`, `msPdfOOUI`, `msSmartScreenProtection` disables).
- `vite.config.ts`: port 8080, host 127.0.0.1, `__APP_VERSION__` define, esbuild minify, ignores `src-tauri`.
- `src-tauri/capabilities/default.json`: `core:default`, `updater:default`, `process:default` for the main window.

## Build & release

`npm run tauri build` → Vite production build → Rust release profile (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`) → embedded frontend → signed NSIS + MSI installers + updater artifacts in `src-tauri/target/release/bundle/`. The generated NSIS script (`src-tauri/target/release/nsis/x64/installer.nsi`) includes `installer-hooks.nsh` via `!include` and inserts `NSIS_HOOK_POSTUNINSTALL` into the uninstaller. Signing needs `TAURI_SIGNING_PRIVATE_KEY` (and optionally `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) in the environment. Pushing a `v*` tag triggers `.github/workflows/release.yml`, which builds on `windows-latest` and creates a draft GitHub Release with installers, `.sig` files and `latest.json` attached (published manually or via `gh release edit --draft=false`).

## Update mechanism

- **v0.6.0 (signed):** Settings → About → **Check for updates** (manual only) calls the updater plugin `check()` against `https://github.com/im-srr/revive-pc-cleaner/releases/latest/download/latest.json`. The dialog shows version, body, date and installer size (HEAD probe via WinHTTP after validating the asset URL belongs to this repo's GitHub release downloads). `downloadAndInstall` emits progress events, the plugin verifies the minisign signature using the embedded pubkey, runs the installer passively and the app calls `relaunch()`. Nothing runs at startup, and updates never install without the dialog confirmation.
- **Fallback:** if the plugin endpoint fails (offline, no `latest.json` yet), the existing `updates::check_async` WinHTTP HEAD to `/releases/latest` reads the redirect tag and compares semver triples against `CARGO_PKG_VERSION`, offering the Releases link.
