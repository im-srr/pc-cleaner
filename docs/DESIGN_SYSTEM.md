# Ink & Azur — Revive PC Cleaner Design System

The visual language is derived from the owner's reference (deep-blue atmosphere, left icon rail, hero visual, stacked translucent actions) and re-expressed as a current product system: surface-first hierarchy, crisp variable type, bento composition, restrained luminosity, purposeful interactive motion. Tokens are implemented in `src/styles/tokens.css`; base rules in `src/styles/base.css`.

## Principles

1. **Surfaces, not borders.** Four tone-on-tone levels carry hierarchy. Borders are 1 px translucent hairlines. Only the Smart Care hero uses an atmospheric gradient, painted as static radial + linear layers with **no** `filter: blur()`.
2. **Typography is the character.** Bundled Geist variable sans and Geist Mono; tight display tracking; tabular numerals everywhere metrics appear.
3. **Dense where it counts.** Bento dashboard at the top of Smart Care; lists and tables for data; no card-inside-card nesting.
4. **Motion is feedback.** Short, GPU-cheap transforms/opacity tied to user action; all gated by reduced-motion and performance profile.
5. **Truthful state.** Colors never carry meaning alone: every badge/state pairs color with icon or text.

## Color tokens

Tokens are authored in OKLCH and exported as sRGB values in `tokens.css`. Theme switches via `html[data-theme="dark" | "light"]`; the settings store resolves `system` via `prefers-color-scheme`.

### Shared ink ramp

`ink-950 #050a17` · `ink-900 #081226` · `ink-850 #0b1a33` · `ink-800 #0f2445` · `ink-700 #173966` · `ink-600 #2459a6` · `ink-500 #4d9bff` · `ink-400 #7ab6ff` · `ink-300 #a9d0ff`

### Semantic roles

| Token | Dark | Light |
|---|---|---|
| `--canvas` | `#070d1a` | `#f5f8fd` |
| `--surface-1` | `#0c1528` | `#ffffff` |
| `--surface-2` | `#111f37` | `#eef3fa` |
| `--surface-3` | `#162b4a` | `#e3ebf6` |
| `--surface-hover` | `#192f51` | `#e9f0f9` |
| `--hairline` | `rgba(148,184,255,.12)` | `rgba(15,36,69,.10)` |
| `--hairline-strong` | `rgba(148,184,255,.22)` | `rgba(15,36,69,.18)` |
| `--text` | `#f2f6fd` | `#0a1628` |
| `--text-2` | `#b4c5e0` | `#324a67` |
| `--text-3` | `#7d93b3` | `#5f7591` |
| `--accent` | `#5aa7ff` | `#1d63d6` |
| `--accent-strong` | `#8cc1ff` | `#154faf` |
| `--accent-soft` | `rgba(90,167,255,.14)` | `rgba(29,99,214,.12)` |
| `--on-accent` | `#04101f` | `#ffffff` |
| `--success` | `#34c58a` | `#0e9f6e` |
| `--warning` | `#f0b443` | `#b87912` |
| `--danger` | `#f0655d` | `#d1433b` |
| `--focus` | `#7ab6ff` | `#1d63d6` |

Each semantic color has a `-soft` container tint. Additional dark-only tokens: `--scrim rgba(3,8,18,.66)`, light: `--scrim rgba(10,22,40,.28)`.

### Atmosphere (hero only)

```css
background:
  radial-gradient(120% 140% at 12% 0%, var(--hero-glow-1) 0%, transparent 55%),
  radial-gradient(100% 110% at 92% 8%, var(--hero-glow-2) 0%, transparent 52%),
  linear-gradient(180deg, var(--hero-from) 0%, var(--hero-to) 100%);
```

Dark: glow `#153c78 / #1e63c4`, from/to `#08152b → #0a1c38`. Light: glow `#d6e6fd / #b9d4fa`, from/to `#eaf2ff → #a9c7f6`. Hero action rows use `--hero-row` (`rgba(255,255,255,.08)` dark / `.42` light) with `--hero-hairline` and hover variants.

### Usage rules

- Accent ≤ 10% of visible surface: primary buttons, active nav, selection, focus.
- Semantic colors only for state (badges, warnings, danger actions, progress tones).
- Body text contrast ≥ 4.5:1; large text and controls ≥ 3:1, checked on both themes.
- **Data-viz palette:** azure `#5aa7ff`, aqua `#3fd4c4`, lime `#9adb5b`, amber `#f0b443`, coral `#f0655d`, slate `#8fa3c4`. Used by the inline SVG `Sparkline` (no chart library): thin 2 px polyline + 12% opacity area, `aria-hidden="true"` because the numeric values are always shown as text beside it.

## Typography

- **Sans:** `'Geist', 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif` — bundled `src/assets/fonts/geist-var.woff2` (29 KB, SIL OFL, weights 100–900, `font-display: swap`).
- **Mono:** `'Geist Mono', 'Cascadia Mono', Consolas, monospace` — `geist-mono-var.woff2` (23 KB) for paths, IDs, registry keys.
- **Scale:** caption 11/16 · small 12/18 · body-sm 13/20 · body 14/22 · lead 16/26 · h3 18/26 · h2 22/30 · h1 28/36 · display 40/46. Weights 400 / 500 / 600; display tracking −0.02em.
- **Numerals:** `font-variant-numeric: tabular-nums` on every metric, size and percentage (`.tabular`).
- **Copy:** sentence case labels and verbs ("Clean 12 items · 1.2 GB", "Run as administrator"); empty states explain what belongs there and offer the next action; errors state what failed and how to recover.
- **Taskbar overlay (v0.6.0):** native `Segoe UI Variable` 11 px semibold for Windows taskbar integration, not Geist. It is drawn by the Rust process into a layered DIB via GDI — no WebView, so design tokens do not apply there; text colors follow the taskbar light/dark contrast and metrics repaint only when values change.

Licenses: `docs/licenses/geist-OFL.txt`.

## Spacing, shape, depth

| Token | Value | Use |
|---|---|---|
| `--space-1/2/3/4/6/9/12/16` | 4 / 8 / 12 / 16 / 24 / 36 / 48 / 64 px | 4 px base rhythm |
| `--radius-sm/md/lg/xl/pill` | 8 / 12 / 16 / 22 / 999 px | controls · inputs/buttons · cards · hero/bento · badges/chips |
| `--shadow-1/2` | none (dark) · `0 1px 2px` / `0 12px 32px rgba(10,22,40,.1)` (light) | dark depth is tonal + `--hairline-inset` inner highlight |
| `--sidebar-width` | 232 px (collapses to 72 px icon rail under 1000 px) | shell |
| `--statusbar-height` | 28 px | bottom status bar |
| `--content-max` | 1200 px | page content width |

## Interactive motion system

Motion is required, not decorative, and always interruptible.

| Token | Value | Use |
|---|---|---|
| `--dur-micro` | 90 ms | button press |
| `--dur-fast` | 140 ms | hover/tint |
| `--dur-base` | 220 ms | panels, toggles, sliding indicators |
| `--dur-slow` | 320 ms | overlays, page entry |
| `--ease-out` | `cubic-bezier(0.2, 0.9, 0.2, 1)` | default |
| `--ease-spring` | `cubic-bezier(0.3, 1.25, 0.4, 1)` | toggles, checkbox pop, toast in |
| `--ease-in` | `cubic-bezier(0.4, 0, 1, 1)` | exits (~70% of entrance) |

Implemented interactions (verify in components):

1. **Sidebar active indicator** — one shared pill glides between items (220 ms `--ease-out`); measured via `offsetTop` so it works across the nav spacer above utility links.
2. **Buttons** — hover tint 140 ms; active `scale(0.98) translateY(1px)` 90 ms.
3. **Switch / checkbox** — knob translates with slight spring overshoot 180 ms; checkbox box tints and pops `0.8 → 1` 140 ms; indeterminate dash.
4. **Segmented control** — active thumb translates 200 ms `--ease-out`; icon/label color crossfade.
5. **Progress** — determinate bars use `transform: scaleX` (`--dur-base`); indeterminate bar slides; Smart Care score ring animates `stroke-dashoffset` 500 ms; job pulse dot.
6. **Lists & selection** — row hover 140 ms; selected rows tint `--accent-soft`; floating action bars slide up 220 ms.
7. **Dialogs & toasts** — dialog backdrop fades 140 ms; panel `translateY(8px) scale(.97) → 1` 220 ms; toasts enter with spring 220 ms and show a shrinking lifetime line that pauses on hover.
8. **Page transitions** — keyed pages enter with 320 ms fade + 4 px rise (`pageIn`).
9. **Hover details** — hero action rows lighten; nav icons take accent color on active.
10. **Live telemetry** — updates crisply, no tweening, to protect low-end CPUs.
11. **Taskbar monitor (v0.6.0)** — no animation; repaint only when text changes.
12. **Update dialog (v0.6.0)** — uses the standard Dialog choreography; facts list (version/size/published) and scrollable release notes sit above a determinate `ProgressBar` driven by updater download events. Confirm becomes a guarded action while downloading, and Esc/Later does nothing mid-install.

### Reduced motion & performance profile

- `settings.apply()` sets `data-motion="reduced"` when the OS setting or app setting asks for it; `base.css` forces animation/transition durations to 1 ms. Verify in Settings → Motion.
- `data-profile="low"` disables `.decorative` loops (hero orbs remain static gradients).
- Never animate `width`, `height`, `top`, `left`; never loop decorative motion; no animated gradients or parallax.

## Layout & shell

- **Shell:** 232 px sidebar (brand mark, nav, admin status footer) · main scroll area (max 1200 px, 24/36 px padding) · 28 px status bar (admin / active job progress / version).
- Sidebar collapses to a 72 px icon rail below 1000 px viewport width; labels hide, tooltips use `title`.
- **Page header** (`PageHeader.svelte`): 28 px title, 13 px subtitle, right-aligned verb actions.
- **Smart Care bento:** 12-column grid → 7-col hero card (atmosphere gradient, score ring, copy, primary actions) + 5-col 2×2 live stat stack; below, three result cards; then three "what it checks" cards before first scan.
- **Selection action bars** stick to the bottom of the scroll area with slide-up entry.
- Native Windows title bar retained for accessibility and reliability.

## Component kit (`src/lib/ui/`)

`Icon` · `Button` (primary/secondary/ghost/soft/hero/danger; sm/md; icon, trailingIcon, loading, disabled, ariaLabel) · `Badge` (safe/caution/danger/admin/neutral/info) · `Card` (md/none padding) · `PageHeader` · `StatTile` (label/value/sub/icon/tone) · `ProgressRing` · `ProgressBar` (determinate/indeterminate, progressbar ARIA) · `Sparkline` (inline SVG, no library) · `Checkbox` (checked/indeterminate/disabled, pop animation) · `Toggle` (spring switch) · `SegmentedControl` (sliding thumb, generics) · `SearchInput` (clear button) · `EmptyState` (icon/title/description/action) · `Dialog` (scrim, focus on open, Esc, panel animation, danger variant, optional children) · `ToastStack` (success/error/info/warning, optional action, timer line) · `JobProgress` (phase + pulse + bytes + cancel + bar) · `Icon` (inline SVG sprite map, 1.75 px stroke).

States to design for every component: idle, hover, active, focus-visible, loading, empty, error, disabled, overflow. Checkboxes and toggles expose ARIA (`role="switch"`, `aria-checked`, labels); dialogs use `role="dialog" aria-modal="true"`.

## Accessibility

- Global `:focus-visible` 2 px outline with 2 px offset (`--focus`); never removed.
- Semantic `<button>`, real `<input>` under custom checkbox styling; labels via `aria-label`; live regions on toasts (`aria-live="polite"`).
- Dialogs focus the panel on open, close on Esc, scrim is a real button for keyboard dismissal.
- Contrast targets: 4.5:1 body, 3:1 large text/controls; state always has icon/text + color.
- Hit targets: 30–36 px controls (36 px primary), 44 px comfortable buttons planned for future touch layouts.
- **Keyboard shortcuts (v0.6.0):** Ctrl+1 … Ctrl+9 activate sidebar pages in nav order; suppressed while typing in inputs/textarea/select/contenteditable and while a modal dialog is open. Icon-only actions (e.g. Startup open/remove, exclusion remove) carry `aria-label`s.
- Survives 200% zoom and the 940 px minimum window width; sidebar icon-rail layout below 1000 px.

## Do / Don't

- ✅ Use surface steps + hairline borders. ❌ Don't stack drop shadows or put cards inside cards.
- ✅ Use gradient only on the Smart Care hero. ❌ Don't gradient-fill buttons or add neon glows.
- ✅ Use accent for one primary action per area. ❌ Don't use accent for body copy or multiple competing CTAs.
- ✅ Keep motion short, state-driven, interruptible. ❌ Don't loop animations, animate layout properties, or tween live CPU/RAM numbers.
- ✅ Use Geist/Geist Mono with tabular numbers. ❌ Don't load remote fonts or add a chart/icon library.
- ✅ Pair every state color with text/icon. ❌ Don't rely on color alone or invent fake metrics.
