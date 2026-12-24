# PC Cleaner

PC Cleaner is a native Windows system monitoring and cleanup utility built with Tauri v2, Svelte 5, and Rust. It runs on the user's machine only, requires no online account, and keeps cleaned items recoverable via a built-in Purge Bin.

## Features

- **System Monitor** — real-time CPU (overall + per core), memory, disks, GPU (DXGI), network throughput, uptime and top processes by CPU.
- **Junk Cleaner** — scan and clean temporary files, browser caches, Windows Update downloads, crash dumps and shader caches, and the Recycle Bin.
- **Leftover Finder** — detect folders in common locations (AppData, ProgramData, Program Files) that no longer belong to an installed application.
- **Registry Cleaner** — find and fix orphaned uninstall entries, invalid startup entries and orphaned App Paths.
- **Purge Bin** — instead of permanent deletion, cleaned items are moved to `%LOCALAPPDATA%\PC-Cleaner\PurgeBin` and can be restored or emptied later.

## Download & Install

Grab the latest Windows installer from the [Releases](../../releases) page:

- `pc-cleaner_<version>_x64-setup.exe` (NSIS, per-user, no admin prompt)
- `pc-cleaner_<version>_x64_en-US.msi` (MSI)

Run the setup file and follow the wizard. The app installs under `%LOCALAPPDATA%\pc-cleaner` and registers itself in Windows **Settings → Apps → Installed apps**.

> The installers are not code-signed yet, so Windows SmartScreen may show "Unknown publisher". Click **More info → Run anyway**.

WebView2 runtime is required; it is preinstalled on Windows 11 and most Windows 10 systems.

## Safety & Security

- **Path validation** — cleanup targets are checked against protected system directories (Windows, System32, AppData, Program Files, etc.) before anything is moved.
- **Registry whitelist & root validation** — known-safe Windows registry keys are excluded from scanning, and only keys under known scan roots can be deleted.
- **Admin enforcement** — items requiring administrator rights are blocked when the app is not running elevated.
- **Registry backup** — a `.reg` backup is written to `%APPDATA%\PC-Cleaner\Backups\` before registry keys/values are deleted.
- **Purge Bin (undo)** — file deletions are moved to `%LOCALAPPDATA%\PC-Cleaner\PurgeBin\` rather than deleted outright.

All scanning and cleaning happens locally; the app makes no network requests.

## Development

### Prerequisites

- Node.js 18+
- Rust (stable) with the MSVC toolchain
- Tauri prerequisites for Windows (Visual Studio Build Tools + WebView2)

### Setup

```bash
npm install
```

### Run in development

```bash
npm run dev          # Vite dev server only
npm run tauri dev    # Desktop app with hot reload
```

### Build for production

```bash
npm run tauri build
```

Artifacts are written to `src-tauri/target/release/bundle/` (`nsis/` for the setup `.exe`, `msi/` for the `.msi`).

> Always build with `npm run tauri build`, not `cargo build` directly — the Tauri CLI embeds the frontend assets and produces the installers. A raw cargo build produces an exe that tries to connect to the dev server (`localhost:8080`).

### Type checking

```bash
npx svelte-check --tsconfig ./tsconfig.json
```

## Project Structure

```
pc-cleaner/
├── src/                      # Frontend (Svelte 5 + TypeScript)
│   ├── App.svelte            # Main UI
│   ├── app.css               # Styles
│   ├── main.ts               # Entry point
│   └── lib/types.ts          # Shared types
├── src-tauri/                # Backend (Rust + Tauri v2)
│   ├── src/
│   │   ├── lib.rs            # Tauri commands
│   │   ├── main.rs           # Binary entry point
│   │   ├── system.rs         # System monitor (sysinfo + DXGI)
│   │   ├── cleanup.rs        # Junk scanning & cleaning
│   │   ├── leftovers.rs      # Leftover folders & installed apps
│   │   ├── registry.rs       # Registry scan, backup & clean
│   │   ├── purge_bin.rs      # Purge Bin restore/empty
│   │   └── models.rs         # Shared data models
│   ├── capabilities/         # Tauri permissions
│   ├── Cargo.toml
│   └── tauri.conf.json       # Tauri configuration
├── docs/ARCHITECTURE.md      # How the pieces fit together
├── CHANGELOG.md
├── LICENSE
├── README.md
├── index.html
├── package.json
├── tsconfig.json
└── vite.config.ts
```

## Tauri Commands

| Command | Description |
|---|---|
| `scan_cleanup` | Scan for junk files |
| `clean_cleanup` | Clean selected junk items (moves to Purge Bin) |
| `scan_leftovers` | Scan for leftover folders |
| `clean_leftovers` | Clean selected leftover folders (moves to Purge Bin) |
| `scan_registry` | Scan for registry issues |
| `clean_registry` | Clean selected registry issues (with `.reg` backup) |
| `list_installed_apps` | List installed applications |
| `get_system_stats` | Get current system statistics |
| `get_top_processes` | Get top processes by CPU |
| `list_purge_bin` | List items in the Purge Bin |
| `restore_purge_bin` | Restore an item from the Purge Bin |
| `empty_purge_bin` | Permanently empty the Purge Bin |

Note: Tauri converts JS camelCase argument keys to Rust snake_case parameters (e.g. `isAdmin` → `is_admin`, `entryId` → `entry_id`).

## Versioning & Releases

- Semantic versioning (`MAJOR.MINOR.PATCH`) tracked in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
- Every notable change is recorded in `CHANGELOG.md`.
- Pushing a `v*` tag (or running the **Release** workflow manually) builds the Windows installers and attaches them to a draft GitHub Release.

## Contributing

This project is public and free to use, but it is **not open for external contributions**. Pull requests and feature requests from others are not accepted. If you find a bug, please open a short issue with reproduction steps; fixes are made by the maintainer.

## License

[MIT](./LICENSE)
