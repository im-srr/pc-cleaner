# Development

[Back to README](../README.md) · [Contributing](../CONTRIBUTING.md)

## Environment

Use Windows, stable Rust, a Node.js version compatible with the checked-in dependencies, and the [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/), including WebView2 and appropriate C++ build tools. The repository recommends MSVC when the required tools are installed. See `package.json` and the CI workflow for the actual supported toolchain.

```sh
git clone https://github.com/im-srr/revive-pc-cleaner.git
cd revive-pc-cleaner
npm ci
npm run dev:app
```

## Commands

| Command | Purpose |
| --- | --- |
| `npm run dev` | Frontend development server |
| `npm run dev:app` | Desktop development with hot reload |
| `npm run check` | Svelte/TypeScript checks |
| `npm run build` | Build frontend assets |
| `npm run check:rust` | Rust compile check |
| `npm run test:rust` | Rust tests |
| `npm run build:fast` | Embedded UI debug build without installer |
| `npm run build:installer` | NSIS release installer |
| `npm run tauri build` | Full desktop release build |

Use the Tauri CLI to package production assets. Release updater artifacts need the signing configuration; never commit private signing keys or their passwords. The project uses `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in its release workflow. Public release tags and publication are maintainer-controlled; do not publish releases from a documentation contribution.

## Project layout

```text
src/                     Svelte frontend
src-tauri/               Rust backend and desktop packaging
docs/                    Technical and user documentation
.github/workflows/       CI and release workflows
```

Keep the existing [architecture guide](ARCHITECTURE.md) and [design system](DESIGN_SYSTEM.md) as the detailed technical references. For UI-only work, use hot reload. For native changes, run Rust checks and tests before packaging. Preserve build caches unless a clean build is necessary.

## Testing expectations

For code changes affecting cleanup, registry access, startup, uninstall, process management or updater behavior, include targeted tests where practical and verify behavior on a disposable Windows environment. Cover failure cases and recovery, not only successful execution. Never test destructive changes against irreplaceable files.
