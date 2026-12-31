# PC Cleaner

A modern, native Windows cleanup and monitoring utility built for **low-end and older PCs**. It is lightweight, fully offline, makes no telemetry calls, and never deletes anything permanently without putting it in a restorable Purge Bin first.

Built with Tauri v2, Rust, Svelte 5, and a custom **Ink & Azur** design system.

## Highlights

- **Smart Care** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â a bento-style cleanup overview with live CPU / RAM / disk / uptime tiles. One scan checks junk files, leftover folders and registry issues, then lets you review and clean safe items.
- **Deep Cleanup** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â temp files, browser caches, Windows Update + Delivery Optimization caches, crash dumps + WER/CBS logs, shader caches, Recent Items & Jump Lists, and the Recycle Bin. Every cleaned item moves to the Purge Bin first.
- **Applications** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â installed programs with install date, estimated age and an **Old install** badge (configurable unused-app threshold, never auto-uninstalled). **Deep uninstall** resolves the registry entry, runs the app's own uninstaller visibly, then scans for targeted leftovers with **High / Medium / Low** confidence while excluding remaining installed apps. Includes the **Leftover Finder**, a **Store & bloatware** tab (native WinRT `PackageManager`, curated allowlist of 16 optional inbox apps plus removable Store/MSIX packages with a Protected-package guard, no PowerShell) and a **Startup** manager. Uninstall stays on Installed apps and refreshes the list.
- **Clutter** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â large files (ÃƒÂ¢Ã¢â‚¬Â°Ã‚Â¥50 MB), developer caches (npm, Yarn, pnpm, pip, VS Code, Cargo, Gradle, NuGet) plus `node_modules`, old installers in Downloads, empty folders, a **duplicate finder** (size ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ 64 KB prefix ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ full hash) and **Space Lens** folder analyzer with breadcrumbs. Everything moves to the Purge Bin after confirmation.
- **Startup** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â Run/RunOnce (HKLM/HKCU/WOW6432) and Startup folder entries with `StartupApproved` state, validated toggles, native registry backup before removal, Purge Bin for shortcuts and admin-gated HKLM actions.
- **Performance** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â a persistent background sampler (only active while a live view needs it) showing CPU per-core, memory, disks, GPU, network, uptime, top processes with app icons, friendly **app names**, **Important** / **System32** / **Possibly unnecessary** badges with hover info tooltips, **CPU/Memory sortable headers**, **Disk/Network columns**, a native **Stop process** action (System32 disabled/protected), and **sparklines** for CPU, memory and network history.
- **Taskbar monitor** - optional native Win32 layered overlay docked beside the system tray (or floating above the taskbar on some Windows 11 layouts). Transparent background, GDI+ grid-fitted sharp Segoe UI text in fixed-width columns with right-aligned values so numbers never shift, drawn by a Rust worker - no second WebView and no helper process: upload/download rate, CPU, GPU (PDH), memory and disk with 1 / 2 / 5 s refresh, click-through by default and per-metric toggles. Upload/download arrows use accent/success colors; all other text is neutral. A system tray icon keeps the monitor running in the background after closing the main window. Right-click the monitor panel itself (or the tray icon) for Check for updates, Help, About and Exit; hover and left-clicks still pass through the monitor to the taskbar when Click-through is on.
- **Tweaks** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â a curated, reversible workspace with 10 tweaks: Power plan, Best performance visual effects, Show file extensions, Turn off advertising ID, Disable tailored experiences, Turn off suggested content, Disable Windows feedback requests, Minimize diagnostic data (policy), Disable telemetry service (DiagTrack), Disable SysMain (Superfetch). Each saves its original setting before changing and supports **Revert** and **Restore all**.
- **Registry** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â finds orphaned uninstall entries, invalid startup items and App Paths. Every change is backed up first as a native, typed registry snapshot, with restore from the Backups tab (no `reg.exe` calls).
- **Purge Bin** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â manifest-based restore of files *and folders* to their original paths, configurable retention age, permanent delete and empty bin. Failed removals stay listed (with the error) instead of becoming orphan payloads, and orphan item folders are reconciled automatically on load. Expired items are removed only through the explicit **Remove expired** action (never at startup).
- **Activity** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â local history of cleanups, fixes and restores.
- **Settings** ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â light/dark/system theme, reduced motion, performance profile, taskbar monitor, Purge Bin retention, excluded folders, unused-app threshold, **settings export/import**, administrator status, and **signed in-app updates**. Keyboard shortcuts **Ctrl+1 ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â¦ Ctrl+9** jump between sidebar pages.

## Design system

UI follows the documented **Ink & Azur** system (see [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md)): bundled Geist variable type, OKLCH-authored token palette with light and dark themes, surface-first elevation, bento layouts, and purposeful interactive motion (sliding nav indicator, spring toggles, animated rings and progress bars, sliding segmented tabs, toast/dialog choreography) with reduced-motion and low-end fallbacks.

## Download & install

Grab the latest Windows installer from the [Releases page](https://github.com/im-srr/pc-cleaner/releases/latest):

- `pc-cleaner_<version>_x64-setup.exe` ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â NSIS, per-user, no admin prompt
- `pc-cleaner_<version>_x64_en-US.msi` ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â MSI

Run the setup and follow the wizard. The app installs under `%LOCALAPPDATA%\pc-cleaner` and registers in **Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Apps ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Installed apps**.

> The installers are not Authenticode code-signed yet, so SmartScreen may show "Unknown publisher" and some antivirus products may apply heuristic checks. Click **More info ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Run anyway** after checking the file came from this repository. See [Antivirus & code signing](#antivirus--code-signing).

WebView2 runtime is required; it is preinstalled on Windows 10/11. Windows 10 and 11 x64 are supported.

## Getting updates

- **v0.6.1 (current):** Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ About ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ **Check for updates** is manual-only; nothing contacts the network at startup. The click asks the [Tauri updater plugin](https://tauri.app/plugin/updater/) for the signed `latest.json` manifest on the latest GitHub Release. When an update exists, a dialog shows version, release notes and installer size; **Download & install** downloads the installer, verifies its **minisign signature** against the public key embedded in the app, installs it per-user and relaunches. **Later** dismisses it. If the signed endpoint is unavailable (for example before a release with `latest.json` exists), the app falls back to the native WinHTTP release check and offers the **Releases** link.
- Updates install in place, per-user, preserving settings, Purge Bin, backups and tweak saved state.
- **Signing workflow (maintainers):** the minisign keypair is generated with `npx tauri signer generate --write-keys <path-outside-repo>`; the private key is kept **outside the repository** and supplied to CI as GitHub Actions secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The public key lives in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) with `bundle.createUpdaterArtifacts: true`. A pushed `v*` tag makes `.github/workflows/release.yml` build, sign and upload the installers plus `latest.json` (preferring the NSIS setup) to a draft GitHub Release.

## Uninstall

Uninstall from **Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Apps ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Installed apps ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ pc-cleaner ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Uninstall** (or run the NSIS uninstaller `%LOCALAPPDATA%\pc-cleaner\uninstall.exe`). The uninstaller removes the application files, shortcuts and registry entries, then asks what to do with your PC Cleaner data:

- **No (default) ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â normal uninstall, keep data.** Keeps `%LOCALAPPDATA%\PC-Cleaner` (Purge Bin, restore staging) and `%APPDATA%\PC-Cleaner` (settings, activity history, registry backups, tweak state, exports). If you reinstall PC Cleaner, your settings remain and Purge Bin items are still restorable.
- **Yes ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â delete all PC Cleaner data.** Permanently removes `%LOCALAPPDATA%\PC-Cleaner` (including the Purge Bin, so cleaned items can no longer be restored) and `%APPDATA%\PC-Cleaner` (settings, registry backups, tweaks state, activity, exports). This cannot be undone.

The uninstaller confirmation page also has Tauri's **Delete the application data** checkbox; ticking it selects the delete-all choice (and Tauri removes its own WebView data under `%LOCALAPPDATA%\com.rasel.pc-cleaner` / `%APPDATA%\com.rasel.pc-cleaner`).

**Silent and unattended uninstalls keep data.** Running `uninstall.exe /S`, passive uninstalls (`/P`) and updater uninstalls (`/UPDATE`) never show the prompt and never delete PC Cleaner user data. To remove data non-interactively, uninstall and then delete the folders manually.

Manual cleanup (for example after a silent uninstall, or when uninstalling the MSI package, which has no uninstall prompt):

1. Close PC Cleaner.
2. Uninstall pc-cleaner from **Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Apps ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Installed apps** (or run the uninstaller).
3. Delete `%LOCALAPPDATA%\PC-Cleaner` (Purge Bin and restore staging) and `%APPDATA%\PC-Cleaner` (settings, backups, activity, tweaks state, exports). Optionally also delete Tauri's WebView data folder `%LOCALAPPDATA%\com.rasel.pc-cleaner` if present.

**Purge Bin retention:** cleaned items stay in the Purge Bin until you permanently delete them or run **Remove expired** on the Purge Bin page (with confirmation). Retention never runs at startup, and silent uninstalls keep the bin; configure the age in Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Purge Bin retention. If a file cannot be removed (locked or access denied), the entry stays listed instead of leaving an invisible orphan payload.

## Low-end PC first, full features for everyone

Every machine gets the complete toolset ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â nothing is locked behind "high-end". An **Auto performance profile** detects RAM, CPU cores and whether the system disk is an SSD or HDD (Settings ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ Performance profile) and sets lighter defaults: calmer motion, slower monitor refresh and lower visual load. You can override the profile at any time.

Scanning and monitoring design for low-end hardware:

- Persistent monitor thread instead of spawning a new sampler on every call; samples only when a live view is active. Smart Care uses a light sampler (CPU/RAM/disks only); process, network and GPU enumeration happens only while the Performance page is open.
- Background jobs with progress events, throttled updates and cancellation flags.
- Scans run lazily when you open a page, not all at startup.
- Native taskbar monitor repaints only when text changes and uses a single lightweight Win32 worker thread.
- No web fonts from the network, no chart libraries, no icon libraries, no CSS blur filters; the only bundled assets are two small Geist woff2 files.

## Safety & security

- **Allowlist-root validation**: a cleanup target must live inside the safe root for its category, never the root itself, with path traversal, protected system locations and symlink/reparse points rejected.
- **Protected locations**: Windows, System32, WinSxS, Program Files, ProgramData, AppData, TEMP roots and drive roots are never deletion targets.
- **Purge Bin first**: file and folder deletions are moved to `%LOCALAPPDATA%\PC-Cleaner\PurgeBin` with a manifest (`index.json`) recording original path, type, size, category and source.
- **Registry whitelist**: only specific whitelisted Run values skip validation; whole roots are never whitelisted. Deletions are rejected outside known scan roots and backed up first using a native, typed JSON registry snapshot in `%APPDATA%\PC-Cleaner\Backups\registry`; restore works through Win32 registry APIs with no external tools.
- **Tweaks revert**: every tweak saves its original registry/visual/power state under `%APPDATA%\PC-Cleaner\Tweaks\state.json` before applying; individual Revert and Restore all are confirmed and admin-required tweaks re-check real elevation.
- **Startup safety**: toggles and removals are validated server-side; registry entries are backed up before removal, Startup folder shortcuts move to the Purge Bin.
- **No hidden child processes**: v0.2.1 removed every `cmd`/`curl`/`reg` child-process call; v0.6.0 keeps that rule. Links and folders open through Windows Shell (`ShellExecuteEx`); manual update checks use Windows WinHTTP or the Tauri updater plugin; registry backup/restore is pure Rust; the taskbar overlay is drawn in-process. The only child processes are the app's own **visible** uninstaller launched from Applications and the signed updater installer launched after you click **Download & install**.
- **Signed updates**: installers are verified with the embedded minisign public key before installation; no update runs or downloads automatically.
- **Settings import validation**: `import_settings` only accepts existing `.json` files directly inside `%APPDATA%\PC-Cleaner\exports`, rejects traversal/reparse points and sanitizes every field.
- **Explicit confirmations**: every cleanup (including Smart Care), clutter move, uninstall-related leftover clean, registry fix, tweak apply/revert, startup removal, restore, settings import and Purge Bin purge asks for confirmation first. Retention pruning is manual ("Remove expired").
- **Admin on demand**: the app runs as a standard user. Actions under HKLM / system locations return a typed admin error, and the UI offers a "Restart as administrator" relaunch.
- **Excluded folders** are skipped in cleanup, leftover scans and clutter scans/cleans.
- **Offline by default**: no accounts, no telemetry, no cloud, no background requests from the app's own code. Only manual actions you click (update check/download, Releases, uninstaller launch) make network or process calls. WebView2 (Microsoft's signed runtime) is launched with background networking disabled, though the runtime itself may still maintain its own connections; PC Cleaner's own process opens no sockets at launch.

## Antivirus & code signing

PC Cleaner is a cleanup utility, so it legitimately moves files and edits registry keys when you ask it to ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â behavior that heuristic engines (e.g. Kaspersky System Watcher `PDM:Trojan.Win32.Generic`, Microsoft Defender) can flag on **unsigned, low-reputation binaries**.

v0.2.1 removed every controllable heuristic trigger: no hidden `cmd`/`curl`/`reg` child processes, no startup network check, WebView2 background networking disabled via launch arguments, no startup file deletion, no all-process enumeration on launch, no background GPU/DXGI enumeration, proper writer/copyright metadata, and explicit confirmations for all destructive actions. v0.6.0 carries all of that forward: the update download/install and the app's own visible uninstaller launch only after explicit user clicks, and updates are signature-verified.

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

> Always build releases with `npm run tauri build`, not `cargo build` directly ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â the Tauri CLI embeds frontend assets and produces the NSIS/MSI installers. A raw cargo release build points the window at the dev server.
>
> Because `bundle.createUpdaterArtifacts` is enabled, a release build also needs the signing key. Set `TAURI_SIGNING_PRIVATE_KEY` to the private key path/content (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if it has a password) before running `npm run tauri build`.

### Build times & fast iteration

The full release build runs Rust **fat LTO** (`lto = true`, `codegen-units = 1`), which is what keeps the installer small for low-end PCs but takes several minutes on older CPUs. Use the right loop for each change:

| Change | Command | Why |
|---|---|---|
| Svelte/CSS only | `npm run dev:app` (or `npm run check`) | HMR; Rust is not recompiled |
| Rust logic | `npm run check:rust` then `npm run dev:app` | Incremental debug compile, no LTO |
| Test embedded UI locally | `npm run build:fast` ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ `src-tauri/target/debug/pc-cleaner.exe` (keep `WebView2Loader.dll` beside it) | Debug profile, embedded assets, no installer/LTO |
| Need a local setup exe | `npm run build:installer` | NSIS only, skips MSI bundling |
| Public release | `git tag vX.Y.Z && git push origin vX.Y.Z` | GitHub Actions builds on a fast MSVC runner with Rust cache; fat LTO runs there instead of your machine |

Keep `src-tauri/target`, `node_modules` and the npm/cargo caches ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â cleaning them forces a full rebuild. Full LTO is kept only for shipped builds; don't switch back and forth between LTO settings in the same target directory (Cargo invalidates the cache).

## Project structure

```
pc-cleaner/
ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ src/                          # Svelte 5 frontend
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ App.svelte                # App shell, sidebar, status bar, page router, Ctrl+1..9 shortcuts
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ main.ts                   # mount(App)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ styles/
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ tokens.css            # Ink & Azur design tokens + @font-face
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ base.css              # Reset, focus, scrollbars, reduced motion
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ assets/fonts/             # Geist / Geist Mono variable woff2 (OFL)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ lib/
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡       ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ api.ts                # Typed Tauri command wrappers (+ updater/process plugin use in Settings)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡       ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ types.ts              # Shared models (camelCase mirrors of serde)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡       ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ format.ts             # Bytes, rates, dates
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡       ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ stores/               # settings, jobs, toasts (.svelte.ts)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡       ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ ui/                   # Component kit (Button, Card, Dialog, Sparkline, ...)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡       ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ pages/                # SmartCare, Cleanup, Applications, Clutter, Startup,
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡                                 # Performance, Tweaks, Registry, PurgeBin, Activity, Settings
ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ src-tauri/                    # Rust backend
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ src/
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ lib.rs                # Command registration, state, plugin setup
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ jobs.rs               # Cancellation + throttled progress events
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ settings.rs           # JSON settings, validation, export/import
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ activity.rs           # Local activity log (JSONL)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ admin.rs              # Elevation + relaunch-as-admin + ShellExecute open
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ profile.rs            # Hardware detection / performance profile
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ system.rs             # Persistent MonitorService sampler
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ apps.rs               # Deep uninstall, targeted leftover scan + confidence
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ startup.rs            # Startup Manager (Run keys, Startup folders, StartupApproved)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ store_apps.rs         # WinRT PackageManager Store apps + curated bloatware allowlist
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ clutter.rs            # Large files, dev caches, installers, empty folders, duplicates, Space Lens
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ tweaks.rs             # Curated tweaks with saved-state revert
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ taskbar.rs            # Native Win32 taskbar resource monitor overlay
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ updates.rs            # Manual WinHTTP update check + asset size probe
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ cleanup.rs            # Junk scanning & cleaning
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ leftovers.rs          # Installed apps & leftover finder
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ registry.rs           # Registry scan, backup & clean
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ core/                 # paths (safety), purge_bin v2, native registry backup, pdh.rs (PDH counters)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ installer-hooks.nsh       # NSIS uninstall hook (keep data vs delete-all prompt)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ capabilities/             # Tauri permissions (core:default, updater:default, process:default)
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ tauri.conf.json           # bundle.createUpdaterArtifacts, windows.nsis.installerHooks + plugins.updater
ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ docs/
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ ARCHITECTURE.md
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ DESIGN_SYSTEM.md
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬Å¡   ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ licenses/geist-OFL.txt
ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ .github/workflows/release.yml # Tag v* ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ signed build ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ latest.json + draft release
ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ CHANGELOG.md
ÃƒÂ¢Ã¢â‚¬ÂÃ…â€œÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ LICENSE
ÃƒÂ¢Ã¢â‚¬ÂÃ¢â‚¬ÂÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ÃƒÂ¢Ã¢â‚¬ÂÃ¢â€šÂ¬ README.md
```

## Tauri commands (v0.6.1)

| Command | Description |
|---|---|
| `scan_cleanup(jobId)` / `clean_cleanup(items, isAdmin, jobId)` | Scan / clean junk (incl. Delivery Optimization, WER/CBS, Recent & Jump Lists) with progress + cancel |
| `scan_leftovers(jobId)` / `clean_leftovers(items, jobId)` | Scan / clean leftover folders |
| `scan_registry(jobId)` / `clean_registry(items, isAdmin)` | Scan / fix registry issues with native registry backups |
| `list_installed_apps()` | Installed applications from the registry (with install date/age + unused hint) |
| `uninstall_app(hive, keyPath)` | Launch the app's own uninstaller visibly for a validated registry entry |
| `scan_leftovers_for_app(request, jobId)` | Targeted leftover scan with confidence after an uninstall |
| `list_store_apps()` / `list_bloatware()` / `remove_bloatware(packageName)` | WinRT Store packages, curated bloatware catalog, validated per-user removal |
| `list_startup()` / `set_startup_enabled(item, enabled)` / `remove_startup(item)` / `open_startup_location(item)` | Startup Manager enumeration, validated toggle/remove/open |
| `scan_clutter(kind, jobId)` / `delete_clutter(items, jobId)` | Large files, dev caches, old installers, empty folders (scan + Purge Bin move) |
| `scan_duplicates(jobId)` / `analyze_folder(path?)` | Duplicate finder and Space Lens folder analysis |
| `list_tweaks()` / `apply_tweak(id)` / `revert_tweak(id)` / `set_power_plan(plan)` / `revert_all_tweaks()` | Curated tweaks with saved-state revert |
| `get_system_stats()` / `get_top_processes(limit)` | Latest persistent monitor snapshot |
| `monitor_set_active(active, intervalMs, full)` | Start/stop background sampling (`full` enables process/network/GPU sampling for Performance) |
| `taskbar_configure(settings)` | Apply taskbar monitor settings to the native overlay |
| `job_cancel(jobId)` | Cancel an active scan/clean job |
| `list_purge_bin()` / `restore_purge_bin(entryId)` / `delete_purge_bin_entry(entryId)` / `empty_purge_bin()` / `prune_purge_bin()` | Purge Bin v2 |
| `get_settings()` / `set_settings(settings)` | Persisted settings |
| `export_settings()` / `import_settings(path)` | Timestamped settings snapshot in `%APPDATA%\PC-Cleaner\exports` / validated import |
| `list_activity(limit)` / `clear_activity()` | Activity history |
| `list_registry_backups()` / `restore_registry_backup(id)` | Registry backups |
| `profile_detect()` / `admin_status()` / `restart_elevated()` | Machine profile + elevation |
| `check_updates()` / `probe_update_asset(url)` / `open_releases()` / `open_data_folder()` | Manual update check fallback, installer size probe, links |

Arguments use camelCase on the JS side (mapped to snake_case Rust parameters): `jobId`, `isAdmin`, `intervalMs`, `entryId`, `keyPath`, `packageName`.

## Roadmap

- **v0.6.6** (current): taskbar monitor wider column gaps, regular 11 px neutral text; tray right-click menu Check for updates / Help / About / Exit; cleanup scan skips in-use temp/recent files with friendly locked-file errors.
- **v0.6.5**: browser caches remain visible in Cleanup while the browser is running, labelled "(close browser to clean)" and marked Review.: cleanup/leftovers/clutter/registry per-item results (`movedIds`/`skippedIds`) so failed or locked items stay visible; per-item admin skipping; running browsers skipped during cache scan; taskbar monitor transparent fixed-column Segoe UI layout and close-to-tray background operation.: Purge Bin failed removals keep entries and orphan payload folders are reconciled on load; NSIS uninstaller prompt for normal uninstall (keep data, default) vs delete-all data, with silent/update uninstalls keeping data; docs updated.
- **v0.6.4**: cleanup/leftovers/clutter/registry per-item results (`movedIds`/`skippedIds`) so failed or locked items remain visible instead of reappearing later; per-item admin skipping instead of aborting the whole batch; running browsers skipped during cache scan; taskbar monitor transparent fixed-column Segoe UI layout and close-to-tray background operation.
- **v0.6.0**: Applications deep uninstaller + leftover confidence, Startup Manager, native WinRT Store/Appx listing + curated bloatware removal, unused-app heuristic, Clutter (large files, dev caches + `node_modules`, old installers, empty folders, duplicates, Space Lens), Cleanup expansion (Delivery Optimization, WER/CBS, Recent & Jump Lists), Performance sparklines + native taskbar resource monitor, Tweaks workspace with saved-state revert, signed in-app updates, settings export/import and keyboard shortcuts.
- **v0.2.1** (antivirus hardening): removed all hidden child processes (`curl`/`cmd`/`reg`), removed startup network check and startup Purge Bin pruning, light/full monitor modes (no process/GPU enumeration at launch), explicit Smart Care confirmation, native JSON registry backups, PE metadata; docs updated.
- **v0.2.0**: platform foundation, Ink & Azur design system, Smart Care, fixed cleanup safety & registry scanners, Purge Bin v2, persistent monitor, settings/activity, update notifier.
- **Future**: Authenticode code-signing certificate and vendor reputation work; further accessibility and polish passes.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the engineering details.

Security design and private vulnerability reporting are documented in [`SECURITY.md`](./SECURITY.md).

## Contributing

This project is public and free to use, but it is **not open for external contributions**. Pull requests and feature requests from others are not accepted. Bug reports with reproduction steps are welcome as short issues; fixes are made by the maintainer.

## License

[MIT](./LICENSE). Bundled Geist / Geist Mono fonts are licensed under the SIL Open Font License (see `docs/licenses/geist-OFL.txt`).
