# PC Cleaner

A modern, native Windows cleanup and monitoring utility built for **low-end and older PCs**. It is lightweight, fully offline, makes no telemetry calls, and never deletes anything permanently without putting it in a restorable Purge Bin first.

Built with Tauri v2, Rust, Svelte 5, and a custom **Ink & Azur** design system.

## Highlights

- **Smart Care** — a bento-style cleanup overview with live CPU / RAM / disk / uptime tiles. One scan checks junk files, leftover folders and registry issues, then lets you review and clean safe items.
- **Deep Cleanup** — temp files, browser caches, Windows Update cache, crash dumps and shader caches, and the Recycle Bin. Every cleaned item moves to the Purge Bin first.
- **Applications** — list installed programs and run the **Leftover Finder** for folders that no longer belong to any installed app. (Deep uninstall with post-uninstall leftover scan, Store apps, unused apps and bloatware removal arrive in v0.3.0.)
- **Performance** — a persistent background sampler (only active while a live view or the future taskbar monitor needs it) showing CPU per-core, memory, disks, GPU, network, uptime and top processes.
- **Registry** — finds orphaned uninstall entries, invalid startup items and App Paths. Every change is backed up first as a native, typed registry snapshot, with restore from the Backups tab (no `reg.exe` calls).
- **Purge Bin** — manifest-based restore of files *and folders* to their original paths, retention rules, permanent delete.
- **Activity** — local history of cleanups, fixes and restores.
- **Settings** — light/dark/system theme, reduced motion, performance profile, Purge Bin retention, excluded folders, administrator status, update checks.

## Design system

UI follows the documented **Ink & Azur** system (see [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md)): bundled Geist variable type, OKLCH-authored token palette with light and dark themes, surface-first elevation, bento layouts, and purposeful interactive motion (sliding nav indicator, spring toggles, animated rings and progress bars, sliding segmented tabs, toast/dialog choreography) with reduced-motion and low-end fallbacks.

## Download & install

Grab the latest Windows installer from the [Releases page](https://github.com/im-srr/pc-cleaner/releases/latest):

- `pc-cleaner_<version>_x64-setup.exe` — NSIS, per-user, no admin prompt
- `pc-cleaner_<version>_x64_en-US.msi` — MSI

Run the setup and follow the wizard. The app installs under `%LOCALAPPDATA%\pc-cleaner` and registers in **Settings → Apps → Installed apps**.

> The installers are not code-signed yet, so SmartScreen may show "Unknown publisher" and some antivirus products may apply heuristic checks. Click **More info → Run anyway** after checking the file came from this repository. See [Antivirus & code signing](#antivirus--code-signing).

WebView2 runtime is required; it is preinstalled on Windows 10/11. Windows 10 and 11 x64 are supported.

## Getting updates

- **v0.2.x:** Settings → About has **Check for updates** (manual only). It asks GitHub for the latest release through Windows' built-in WinHTTP client and shows the result; nothing downloads automatically and **no network request is made at startup**.
- Updates install in place, per-user, preserving settings, Purge Bin and backups.
- **Planned (v0.6.0):** signed in-app updater with Notify / auto-install / off, verified with a minisign key.

## Low-end PC first, full features for everyone

Every machine gets the complete toolset — nothing is locked behind "high-end". An **Auto performance profile** detects RAM, CPU cores and whether the system disk is an SSD or HDD (Settings → Performance profile) and sets lighter defaults: calmer motion, slower monitor refresh and lower visual load. You can override the profile at any time.

Scanning and monitoring design for low-end hardware:

- Persistent monitor thread instead of spawning a new sampler on every call; samples only when a live view is active. Smart Care uses a light sampler (CPU/RAM/disks only); process, network and GPU enumeration happens only while the Performance page is open.
- Background jobs with progress events, throttled updates and cancellation flags.
- Scans run lazily when you open a page, not all at startup.
- No web fonts from the network, no chart libraries, no icon libraries, no CSS blur filters; the only bundled assets are two small Geist woff2 files.

## Safety & security

- **Allowlist-root validation**: a cleanup target must live inside the safe root for its category, never the root itself, with path traversal, protected system locations and symlink/reparse points rejected.
- **Protected locations**: Windows, System32, WinSxS, Program Files, ProgramData, AppData, TEMP roots and drive roots are never deletion targets.
- **Purge Bin first**: file and folder deletions are moved to `%LOCALAPPDATA%\PC-Cleaner\PurgeBin` with a manifest (`index.json`) recording original path, type, size, category and source.
- **Registry whitelist**: only specific whitelisted Run values skip validation; whole roots are never whitelisted. Deletions are rejected outside known scan roots and backed up first using a native, typed JSON registry snapshot in `%APPDATA%\PC-Cleaner\Backups\registry`; restore works through Win32 registry APIs with no external tools.
- **No hidden child processes**: v0.2.1 removed every `cmd`/`curl`/`reg` child-process call. Links and folders open through Windows Shell (`ShellExecuteEx`); update checks use Windows WinHTTP; registry backup/restore is pure Rust. Nothing is deleted or downloaded at startup.
- **Explicit confirmations**: every cleanup (including Smart Care), registry fix, restore and Purge Bin purge asks for confirmation first. Retention pruning is manual ("Remove expired").
- **Admin on demand**: the app runs as a standard user. Actions under HKLM / system locations return a typed admin error, and the UI offers a "Restart as administrator" relaunch.
- **Excluded folders** are skipped in cleanup, leftover scans and clean operations.
- **Offline by default**: no accounts, no telemetry, no cloud, no background requests from the app's own code. Only the manual update check and the "Releases" button make network requests, when you click them. WebView2 (Microsoft's signed runtime) is launched with background networking disabled, though the runtime itself may still maintain its own connections; PC Cleaner's own process opens no sockets at launch.

## Antivirus & code signing

PC Cleaner is a cleanup utility, so it legitimately moves files and edits registry keys when you ask it to — behavior that heuristic engines (e.g. Kaspersky System Watcher `PDM:Trojan.Win32.Generic`, Microsoft Defender) can flag on **unsigned, low-reputation binaries**.

v0.2.1 removes every controllable heuristic trigger: no hidden `cmd`/`curl`/`reg` child processes, no startup network check, WebView2 background networking disabled via launch arguments, no startup file deletion, no all-process enumeration on launch, no background GPU/DXGI enumeration, proper writer/copyright metadata, and explicit confirmations for all destructive actions.

No developer can *guarantee* zero detections by every antivirus without a trusted identity. The permanent fix is signing releases with an Authenticode code-signing certificate (OV/EV) and building reputation; that is planned when the project is ready to distribute widely. Until then, if an engine flags the app:

1. Verify the installer SHA-256 matches the GitHub Release asset.
2. Add an exclusion for the installed folder or restore the file from quarantine.
3. Report the false positive to the vendor with the file and detection name (Kaspersky: https://support.kaspersky.com/common/error/other/1870 / OpenTip).

## Development

### Prerequisites

- Node.js 18+
- Rust stable (the project currently builds with the GNU toolchain on this machine; MSVC is recommended when Build Tools are available)
- Tauri prerequisites for Windows (Visual Studio Build Tools + WebView2)

### Commands

```bash
npm install
npm run dev            # Vite dev server only
npm run dev:app        # Desktop app with hot reload (tauri dev)
npm run check          # svelte-check (0 errors/warnings)
npm run build          # Production frontend build
npm run check:rust     # Fast Rust compile check
npm run test:rust      # Rust unit tests
npm run build:fast     # Debug build with embedded UI, no installer (~fast iteration)
npm run build:installer # Release NSIS setup only (skips MSI)
npm run tauri build    # Full release: NSIS + MSI -> src-tauri/target/release/bundle/
```

> Always build releases with `npm run tauri build`, not `cargo build` directly — the Tauri CLI embeds frontend assets and produces the NSIS/MSI installers. A raw cargo release build points the window at the dev server.

### Build times & fast iteration

The full release build runs Rust **fat LTO** (`lto = true`, `codegen-units = 1`), which is what keeps the installer small for low-end PCs but takes several minutes on older CPUs. Use the right loop for each change:

| Change | Command | Why |
|---|---|---|
| Svelte/CSS only | `npm run dev:app` (or `npm run check`) | HMR; Rust is not recompiled |
| Rust logic | `npm run check:rust` then `npm run dev:app` | Incremental debug compile, no LTO |
| Test embedded UI locally | `npm run build:fast` → `src-tauri/target/debug/pc-cleaner.exe` (keep `WebView2Loader.dll` beside it) | Debug profile, embedded assets, no installer/LTO |
| Need a local setup exe | `npm run build:installer` | NSIS only, skips MSI bundling |
| Public release | `git tag vX.Y.Z && git push origin vX.Y.Z` | GitHub Actions builds on a fast MSVC runner with Rust cache; fat LTO runs there instead of your machine |

Keep `src-tauri/target`, `node_modules` and the npm/cargo caches — cleaning them forces a full rebuild. Full LTO is kept only for shipped builds; don't switch back and forth between LTO settings in the same target directory (Cargo invalidates the cache).

## Project structure

```
pc-cleaner/
├── src/                          # Svelte 5 frontend
│   ├── App.svelte                # App shell, sidebar, status bar, page router
│   ├── main.ts                   # mount(App)
│   ├── styles/
│   │   ├── tokens.css            # Ink & Azur design tokens + @font-face
│   │   └── base.css              # Reset, focus, scrollbars, reduced motion
│   ├── assets/fonts/             # Geist / Geist Mono variable woff2 (OFL)
│   └── lib/
│       ├── api.ts                # Typed Tauri command wrappers
│       ├── types.ts              # Shared models (camelCase mirrors of serde)
│       ├── format.ts             # Bytes, rates, dates
│       ├── stores/               # settings, jobs, toasts (.svelte.ts)
│       ├── ui/                   # Component kit (Button, Card, Dialog, ...)
│       └── pages/                # SmartCare, Cleanup, Applications, ...
├── src-tauri/                    # Rust backend
│   ├── src/
│   │   ├── lib.rs                # Command registration, state, update check
│   │   ├── jobs.rs               # Cancellation + throttled progress events
│   │   ├── settings.rs           # JSON settings + validation
│   │   ├── activity.rs           # Local activity log (JSONL)
│   │   ├── admin.rs              # Elevation + relaunch-as-admin
│   │   ├── profile.rs            # Hardware detection / performance profile
│   │   ├── system.rs             # Persistent MonitorService sampler
│   │   ├── cleanup.rs            # Junk scanning & cleaning
│   │   ├── leftovers.rs          # Installed apps & leftover finder
│   │   ├── registry.rs           # Registry scan, backup & clean
│   │   └── core/                 # paths (safety), purge_bin v2, native registry backup
│   ├── capabilities/             # Tauri permissions
│   └── tauri.conf.json
├── docs/
│   ├── ARCHITECTURE.md
│   ├── DESIGN_SYSTEM.md
│   └── licenses/geist-OFL.txt
├── .github/workflows/release.yml # Tag v* → build installers → draft release
├── CHANGELOG.md
├── LICENSE
└── README.md
```

## Tauri commands (v0.2)

| Command | Description |
|---|---|
| `scan_cleanup(jobId)` / `clean_cleanup(items, isAdmin, jobId)` | Scan / clean junk with progress + cancel |
| `scan_leftovers(jobId)` / `clean_leftovers(items, jobId)` | Scan / clean leftover folders |
| `scan_registry(jobId)` / `clean_registry(items, isAdmin)` | Scan / fix registry issues with native registry backups |
| `list_installed_apps()` | Installed applications from the registry |
| `get_system_stats()` / `get_top_processes(limit)` | Latest persistent monitor snapshot |
| `monitor_set_active(active, intervalMs, full)` | Start/stop background sampling (`full` enables process/network/GPU sampling for Performance) |
| `job_cancel(jobId)` | Cancel an active scan/clean job |
| `list_purge_bin()` / `restore_purge_bin(entryId)` / `delete_purge_bin_entry(entryId)` / `empty_purge_bin()` / `prune_purge_bin()` | Purge Bin v2 |
| `get_settings()` / `set_settings(settings)` | Persisted settings |
| `list_activity(limit)` / `clear_activity()` | Activity history |
| `list_registry_backups()` / `restore_registry_backup(id)` | Registry backups |
| `profile_detect()` / `admin_status()` / `restart_elevated()` | Machine profile + elevation |
| `check_updates()` / `open_releases()` / `open_data_folder()` | Update notifier + links |

Arguments use camelCase on the JS side (mapped to snake_case Rust parameters): `jobId`, `isAdmin`, `intervalMs`, `entryId`.

## Roadmap

- **v0.2.1** (antivirus hardening): removed all hidden child processes (`curl`/`cmd`/`reg`), removed startup network check and startup Purge Bin pruning, light/full monitor modes (no process/GPU enumeration at launch), explicit Smart Care confirmation, native JSON registry backups, PE metadata; docs updated.
- **v0.2.0**: platform foundation, Ink & Azur design system, Smart Care, fixed cleanup safety & registry scanners, Purge Bin v2, persistent monitor, settings/activity, update notifier.
- **v0.3.0**: deep uninstaller + post-uninstall leftover scan, Store apps, unused-app heuristic, curated bloatware remover, startup manager.
- **v0.4.0**: Clutter — Space Lens disk analyzer, large files, duplicates, dev caches & `node_modules`, old installers, empty folders, broken shortcuts; more cleanup categories.
- **v0.5.0**: Performance upgrades, **taskbar resource monitor** (native Win32 overlay, no extra WebView), curated Tweaks with restore.
- **v0.6.0**: signed auto-update, polish, accessibility audit.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the engineering details.

Security design and private vulnerability reporting are documented in [`SECURITY.md`](./SECURITY.md).

## Contributing

This project is public and free to use, but it is **not open for external contributions**. Pull requests and feature requests from others are not accepted. Bug reports with reproduction steps are welcome as short issues; fixes are made by the maintainer.

## License

[MIT](./LICENSE). Bundled Geist / Geist Mono fonts are licensed under the SIL Open Font License (see `docs/licenses/geist-OFL.txt`).
