<p align="center">
  <img src="docs/assets/banner.png" alt="Revive PC Cleaner - Windows Cleanup &amp; System Monitoring" width="100%" />
</p>

<h1 align="center">Revive PC Cleaner</h1>
<p align="center"><strong>Windows Cleanup &amp; System Monitoring</strong></p>
<p align="center">A lightweight, open-source Windows cleanup and system monitoring utility.</p>
<p align="center">
  <a href="https://github.com/im-srr/revive-pc-cleaner/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/im-srr/revive-pc-cleaner?style=flat-square&color=1689e8"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue?style=flat-square"></a>
  <img alt="Windows 10 and 11 x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square">
  <a href="https://github.com/im-srr/revive-pc-cleaner/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/im-srr/revive-pc-cleaner?style=flat-square"></a>
</p>
<p align="center">
  <a href="https://github.com/im-srr/revive-pc-cleaner/releases/latest"><strong>Download Revive PC Cleaner</strong></a> ·
  <a href="#features">Features</a> ·
  <a href="docs/USER_GUIDE.md">User guide</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

## A cleaner PC, on your terms

Revive PC Cleaner brings disk cleanup, application management and live system monitoring into one desktop application. Designed with older and resource-constrained PCs in mind, it uses a Rust backend and a Svelte interface powered by Tauri.

No account is required. Cleanup and monitoring are local; GitHub network requests support release checks and download statistics. Review cleanup candidates before acting, recover eligible files through the Purge Bin, and manage system settings with built-in backup and revert options.

## Features

| Tool | What it helps you do |
| --- | --- |
| Smart Care | Review system health and selected cleanup candidates in one place. |
| Deep Cleanup | Find temporary data, caches, logs and other removable items. |
| Applications | Review installed programs, uninstall applications, find leftovers and manage eligible Store apps. |
| Clutter | Locate large files, duplicate files, old installers, developer caches and empty folders; explore storage with Space Lens. |
| Startup | Inspect startup entries, change their enabled state and remove selected entries. |
| Performance | Monitor CPU, RAM, GPU, disk, network and running processes. |
| Taskbar monitor | View selected system metrics in a compact native overlay. |
| Tweaks | Review and apply reversible Windows configuration changes. |
| Registry | Inspect selected orphaned or invalid entries and back up supported changes. |
| Purge Bin | Review and restore eligible cleaned files, or explicitly remove them permanently. |
| Activity & Settings | Review local operation history and customize appearance, exclusions, retention and monitoring. |

## Download and install

1. Open the [latest release](https://github.com/im-srr/revive-pc-cleaner/releases/latest).
2. Choose the x64 NSIS `.exe` installer or the x64 `.msi` package.
3. Check the release notes and published SHA-256 checksum before running the installer.
4. Follow the installation wizard. Normal app launches request administrator elevation; quiet startup launches are not elevated.

**Requirements:** Windows 10 or 11 (x64), with Microsoft Edge WebView2 Runtime available.

> [!IMPORTANT]
> The project documents that its Windows installers are not Authenticode-signed. Signed updater artifacts are not the same as Windows code signing. Investigate unexpected security warnings rather than automatically bypassing them. See [Security](SECURITY.md).

## Designed for control

- Review proposed cleanup items and confirm changes before proceeding.
- Restore eligible moved files from the Purge Bin before permanently deleting them.
- Keep supported registry backups and reversible tweak state.
- Protect sensitive locations and reject unsafe paths through backend validation.
- Review application removals and process controls carefully; these are not equivalent to recoverable file cleanup.

No system maintenance utility can guarantee that every operation is risk-free. Keep independent backups of important files.

## Lightweight by design

Adaptive performance profiles, on-demand scans and native monitoring aim to reduce unnecessary resource usage. The interface offers light and dark themes, reduced motion and a compact monitoring experience. Actual resource usage varies by device and enabled features.

## Built with

- [Rust](https://www.rust-lang.org/) and [Tauri v2](https://v2.tauri.app/) for desktop integration
- [Svelte 5](https://svelte.dev/) and TypeScript for the frontend
- [Vite](https://vite.dev/) for frontend development
- The project's Ink & Azur design system

## Development

On Windows, install Node.js, stable Rust, and the [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/im-srr/revive-pc-cleaner.git
cd revive-pc-cleaner
npm ci
npm run dev:app
```

Run `npm run check`, `npm run check:rust` and `npm run test:rust` before submitting code changes. See the [development guide](docs/DEVELOPMENT.md) for build and release details.

## Documentation

| Guide | Purpose |
| --- | --- |
| [User guide](docs/USER_GUIDE.md) | Installation, updates, recovery and uninstalling |
| [Development](docs/DEVELOPMENT.md) | Local setup, checks and build workflows |
| [Architecture](docs/ARCHITECTURE.md) | Existing technical architecture |
| [Design system](docs/DESIGN_SYSTEM.md) | Existing Ink & Azur interface guidelines |
| [Security](SECURITY.md) | Security practices and private vulnerability reporting |
| [Changelog](CHANGELOG.md) | Version history |
| [Contributing](CONTRIBUTING.md) | Proposed contribution workflow |

## Contributing

Bug reports, documentation improvements, design feedback and focused code changes are welcome as proposed contributions. For larger changes, discuss the idea in an [issue](https://github.com/im-srr/revive-pc-cleaner/issues) before starting. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Author

Created and maintained by [Md. Abu Rasel (@im-srr)](https://github.com/im-srr).

## License

Revive PC Cleaner is released under the [MIT License](LICENSE). Existing copyright and attribution remain unchanged.

<p align="center">If you find Revive PC Cleaner useful, consider giving the project a <a href="https://github.com/im-srr/revive-pc-cleaner">star on GitHub</a>.</p>
