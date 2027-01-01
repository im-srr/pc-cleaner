<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { listen } from '@tauri-apps/api/event';
	import Icon from './lib/ui/Icon.svelte';
	import reviveIcon from './assets/revive-icon.png';
	import ProgressBar from './lib/ui/ProgressBar.svelte';
	import ToastStack from './lib/ui/ToastStack.svelte';
	import { settings } from './lib/stores/settings.svelte';
	import { jobs } from './lib/stores/jobs.svelte';
	import { adminStatus, githubStats, monitorSetActive, openRepo, restartElevated } from './lib/api';
	import { toasts } from './lib/stores/toasts.svelte';
	import type { PageId } from './lib/types';

	import SmartCare from './lib/pages/SmartCare.svelte';
	import Cleanup from './lib/pages/Cleanup.svelte';
	import Applications from './lib/pages/Applications.svelte';
	import Clutter from './lib/pages/Clutter.svelte';
	import Startup from './lib/pages/Startup.svelte';
	import Performance from './lib/pages/Performance.svelte';
	import Tweaks from './lib/pages/Tweaks.svelte';
	import Registry from './lib/pages/Registry.svelte';
	import PurgeBin from './lib/pages/PurgeBin.svelte';
	import Activity from './lib/pages/Activity.svelte';
	import Settings from './lib/pages/Settings.svelte';

	interface NavItem {
		id: PageId;
		label: string;
		icon: string;
		group: 'primary' | 'utility';
	}

	const NAV: NavItem[] = [
		{ id: 'smartcare', label: 'Smart Care', icon: 'smartcare', group: 'primary' },
		{ id: 'cleanup', label: 'Cleanup', icon: 'cleanup', group: 'primary' },
		{ id: 'applications', label: 'Applications', icon: 'apps', group: 'primary' },
		{ id: 'clutter', label: 'Clutter', icon: 'folder', group: 'primary' },
		{ id: 'startup', label: 'Startup', icon: 'power', group: 'primary' },
		{ id: 'performance', label: 'Performance', icon: 'performance', group: 'primary' },
		{ id: 'tweaks', label: 'Tweaks', icon: 'zap', group: 'primary' },
		{ id: 'registry', label: 'Registry', icon: 'registry', group: 'primary' },
		{ id: 'purgebin', label: 'Purge Bin', icon: 'purgebin', group: 'utility' },
		{ id: 'activity', label: 'Activity', icon: 'activity', group: 'utility' },
		{ id: 'settings', label: 'Settings', icon: 'settings', group: 'utility' },
	];

	let activePage = $state<PageId>('smartcare');
	let navEl = $state<HTMLElement | null>(null);
	let indicatorTop = $state(0);
	let indicatorHeight = $state(40);
	let navLiquid = $state(false);
	let navLiquidTimer: ReturnType<typeof setTimeout> | undefined;
	let isAdmin = $state(false);
	let ready = $state(false);
	let autoUpdateCheck = $state(false);
	let downloads = $state<number | null>(null);

	let activeJob = $derived(Object.values(jobs.active)[0]);
	let activeJobPct = $derived(
		activeJob && activeJob.total && activeJob.total > 0
			? Math.min(100, (activeJob.current / activeJob.total) * 100)
			: null,
	);

	function pulseNavLiquid() {
		navLiquid = false;
		queueMicrotask(() => {
			navLiquid = true;
			clearTimeout(navLiquidTimer);
			navLiquidTimer = setTimeout(() => {
				navLiquid = false;
			}, 540);
		});
	}

	function navigate(page: PageId) {
		if (activePage === page) return;
		activePage = page;
		pulseNavLiquid();
	}

	function isTypingTarget(target: EventTarget | null): boolean {
		if (!(target instanceof HTMLElement)) return false;
		const tag = target.tagName;
		return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable;
	}

	function onKeydown(e: KeyboardEvent) {
		if (!ready || !e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
		if (isTypingTarget(e.target)) return;
		// Leave keyboard focus to open dialogs (Esc is handled by the dialog itself).
		if (document.querySelector('[role="dialog"][aria-modal="true"]')) return;
		const match = /^[1-9]$/.exec(e.key);
		if (!match) return;
		const item = NAV[Number(match[1]) - 1];
		if (!item) return;
		e.preventDefault();
		navigate(item.id);
	}

	async function measureIndicator() {
		await tick();
		const el = navEl?.querySelector<HTMLElement>('[data-active="true"]');
		if (el) {
			indicatorTop = el.offsetTop;
			indicatorHeight = el.offsetHeight;
		}
	}

	async function runElevated() {
		try {
			await restartElevated();
		} catch (e) {
			toasts.error('Could not restart as administrator', String(e));
		}
	}

	$effect(() => {
		activePage;
		measureIndicator();
	});

	$effect(() => {
		const active = activePage === 'smartcare' || activePage === 'performance';
		const full = activePage === 'performance';
		monitorSetActive(active, settings.value.monitorIntervalMs, full).catch(() => {});
	});

	onMount(() => {
		let disposed = false;
		(async () => {
			await Promise.all([settings.init(), jobs.init()]);
			try {
				isAdmin = await adminStatus();
			} catch {
				isAdmin = false;
			}
			if (!disposed) ready = true;
			await measureIndicator();
			githubStats()
				.then((stats) => {
					if (!disposed) downloads = stats.downloads;
				})
				.catch(() => {});
		})();

		const observer = new ResizeObserver(() => measureIndicator());
		if (navEl) observer.observe(navEl);
		window.addEventListener('resize', measureIndicator);
		let unlistenTray: (() => void) | null = null;
		listen('tray://check-updates', async () => {
			if (activePage !== 'settings') {
				activePage = 'settings';
				pulseNavLiquid();
			}
			await tick();
			autoUpdateCheck = true;
		}).then((fn) => {
			if (disposed) fn();
			else unlistenTray = fn;
		});
		return () => {
			disposed = true;
			observer.disconnect();
			window.removeEventListener('resize', measureIndicator);
			unlistenTray?.();
		};
	});
</script>

<svelte:window onkeydown={onKeydown} />

<div class="shell">
	<aside class="sidebar">
		<div class="brand">
			<span class="brand-mark">
				<img src={reviveIcon} alt="" aria-hidden="true" />
			</span>
			<div class="brand-text">
				<span class="brand-name">Revive PC Cleaner</span>
				<span class="brand-sub">Windows Cleanup &amp; System Monitoring</span>
			</div>
		</div>

		<nav class="nav" bind:this={navEl} aria-label="Primary">
			<span
				class={`nav-indicator${navLiquid ? ' is-liquid' : ''}`}
				style={`transform: translateY(${indicatorTop}px); height: ${indicatorHeight}px`}
				aria-hidden="true"
			>
				<span class="nav-liquid"></span>
			</span>
			{#each NAV as item (item.id)}
				{#if item.group === 'utility' && item.id === 'purgebin'}
					<div class="nav-sep" aria-hidden="true"></div>
				{/if}
				<button
					type="button"
					class={`nav-btn${activePage === item.id ? ' active' : ''}`}
					data-active={activePage === item.id ? 'true' : 'false'}
					aria-current={activePage === item.id ? 'page' : undefined}
					title={item.label}
					onclick={() => navigate(item.id)}
				>
					<Icon name={item.icon} size={18} />
					<span class="nav-label">{item.label}</span>
				</button>
			{/each}
		</nav>

		<div class="sidebar-foot">
			<div class="foot-row">
				{#if isAdmin}
					<span class="admin-pill"><Icon name="shield-check" size={13} /><span>Administrator</span></span>
				{:else}
					<button type="button" class="elevate-link" onclick={runElevated} title="Restart with administrator rights">
						<Icon name="shield" size={13} /><span>Run as administrator</span>
					</button>
				{/if}
				<span class="foot-downloads" title="Total downloads of Revive PC Cleaner GitHub releases">
					<Icon name="download" size={12} />
					<span class="tabular">{downloads !== null ? downloads.toLocaleString() : '—'}</span>
				</span>
			</div>
			<button
				type="button"
				class="github-btn"
				title="Open the Revive PC Cleaner GitHub repository and give it a star"
				onclick={() => openRepo().catch((e) => toasts.error('Could not open GitHub', String(e)))}
			>
				<svg class="gh-mark" viewBox="0 0 24 24" width="14" height="14" aria-hidden="true">
					<path
						fill="currentColor"
						d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.58.11.79-.25.79-.56v-2.01c-3.2.7-3.87-1.54-3.87-1.54-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.71.08-.71 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.7 1.26 3.36.96.1-.75.4-1.26.73-1.55-2.55-.29-5.23-1.28-5.23-5.68 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.18 1.18a11.04 11.04 0 0 1 5.79 0c2.21-1.49 3.18-1.18 3.18-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.83 1.19 3.09 0 4.41-2.69 5.38-5.25 5.67.41.36.78 1.06.78 2.14v3.17c0 .31.21.68.8.56C20.21 21.39 23.5 17.08 23.5 12 23.5 5.65 18.35.5 12 .5Z"
					/>
				</svg>
				<span>Give Star on GitHub</span>
			</button>
			<div class="version-row">
				<span>Lightweight by default</span>
				<span class="mono">v{__APP_VERSION__}</span>
			</div>
		</div>
	</aside>

	<div class="main">
		<main class="content">
			{#if ready}
				{#key activePage}
					<div class="page">
						{#if activePage === 'smartcare'}
							<SmartCare {navigate} />
						{:else if activePage === 'cleanup'}
							<Cleanup {navigate} />
						{:else if activePage === 'applications'}
							<Applications {navigate} />
						{:else if activePage === 'clutter'}
							<Clutter {navigate} />
						{:else if activePage === 'startup'}
							<Startup {navigate} />
						{:else if activePage === 'performance'}
							<Performance />
						{:else if activePage === 'tweaks'}
							<Tweaks />
						{:else if activePage === 'registry'}
							<Registry {navigate} />
						{:else if activePage === 'purgebin'}
							<PurgeBin {navigate} />
						{:else if activePage === 'activity'}
							<Activity {navigate} />
						{:else if activePage === 'settings'}
							<Settings
								{navigate}
								onElevate={runElevated}
								{autoUpdateCheck}
								onAutoCheckHandled={() => {
									autoUpdateCheck = false;
								}}
							/>
						{/if}
					</div>
				{/key}
			{:else}
				<div class="boot">
					<span class="spinner"></span>
					<span>Starting Revive PC Cleaner…</span>
				</div>
			{/if}
		</main>

		{#if activeJob}
			<div class="job-dock glass-surface" role="status" aria-live="polite">
				<span class="job-phase">
					<span class="pulse"></span>
					<span class="sb-job-phase">{activeJob.phase}</span>
				</span>
				<div class="job-progress">
					<ProgressBar value={activeJobPct} height={3} />
				</div>
			</div>
		{/if}
	</div>

	<ToastStack />
</div>

<style>
	.shell {
		display: grid;
		grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
		gap: 16px;
		height: 100%;
		padding: 18px;
		background: transparent;
		position: relative;
	}

	.sidebar {
		display: flex;
		flex-direction: column;
		min-height: 0;
		padding: 20px 14px 14px;
		border-radius: var(--radius-2xl);
		background: var(--card-sheen), var(--surface-1);
		backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		-webkit-backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		border: 1px solid var(--card-border);
		box-shadow: var(--card-shadow);
		overflow: hidden;
	}

	:global([data-profile='low']) .sidebar {
		background: var(--surface-solid);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}

	.brand {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 2px 6px 18px;
		flex-shrink: 0;
	}

	.brand-mark {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 42px;
		height: 42px;
		border-radius: 13px;
		overflow: hidden;
		flex-shrink: 0;
		box-shadow: 0 10px 22px -8px var(--accent-glow);
	}

	.brand-mark img {
		width: 100%;
		height: 100%;
		display: block;
		object-fit: contain;
	}

	.brand-text {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.brand-name {
		font-size: 14px;
		font-weight: 660;
		line-height: 1.2;
		letter-spacing: -0.015em;
		white-space: nowrap;
	}

	.brand-sub {
		font-size: 9.5px;
		color: var(--text-3);
		line-height: 1.25;
		white-space: normal;
		overflow-wrap: anywhere;
	}

	.nav {
		position: relative;
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 3px;
		padding: 2px 0;
		overflow-y: auto;
		overflow-x: hidden;
		scrollbar-width: none;
	}

	.nav::-webkit-scrollbar {
		display: none;
	}

	.nav-sep {
		flex-shrink: 0;
		height: 1px;
		margin: 7px 10px;
		background: var(--hairline);
	}

	.nav-indicator {
		position: absolute;
		top: 0;
		left: 0;
		right: 0;
		pointer-events: none;
		z-index: 0;
		transition:
			transform 520ms cubic-bezier(0.3, 1.26, 0.4, 1),
			height 440ms cubic-bezier(0.3, 1.2, 0.4, 1);
	}

	.nav-liquid {
		position: absolute;
		inset: 0;
		border-radius: 13px;
		background: var(--nav-active);
		border: 1px solid var(--card-border);
		box-shadow:
			0 7px 18px -12px rgba(50, 35, 170, 0.5),
			inset 0 1px 0 rgba(255, 255, 255, 0.45);
		transform-origin: center;
		overflow: hidden;
	}

	.nav-liquid::after {
		content: '';
		position: absolute;
		inset: 3px 9px auto 9px;
		height: 42%;
		border-radius: 9px;
		background: linear-gradient(180deg, rgba(255, 255, 255, 0.55), transparent);
		opacity: 0.6;
		pointer-events: none;
	}

	.nav-indicator.is-liquid .nav-liquid {
		animation: navLiquidMorph 520ms cubic-bezier(0.22, 1.1, 0.35, 1);
	}

	@keyframes navLiquidMorph {
		0% {
			scale: 1 1;
			border-radius: 13px;
		}
		28% {
			scale: 0.9 1.1;
			border-radius: 17px;
		}
		64% {
			scale: 1.045 0.96;
			border-radius: 11px;
		}
		100% {
			scale: 1 1;
			border-radius: 13px;
		}
	}

	.nav-btn {
		position: relative;
		z-index: 1;
		display: flex;
		align-items: center;
		gap: 10px;
		height: 38px;
		padding: 0 12px;
		border-radius: 13px;
		color: var(--text-2);
		font-size: 12.5px;
		font-weight: 550;
		width: 100%;
		flex-shrink: 0;
		text-align: left;
		transition:
			background-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			scale 0.18s var(--ease-out);
	}

	.nav-btn:hover {
		background: var(--surface-hover);
		color: var(--text);
	}

	.nav-btn:active {
		scale: 0.98;
	}

	.nav-btn.active {
		color: var(--accent-strong);
		font-weight: 640;
	}

	.nav-btn.active :global(svg) {
		color: var(--accent);
	}

	.nav-label {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.sidebar-foot {
		margin-top: auto;
		padding: 14px 4px 0;
		display: flex;
		flex-direction: column;
		gap: 8px;
		flex-shrink: 0;
	}

	.foot-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		min-width: 0;
	}

	.admin-pill {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		font-size: 10.5px;
		font-weight: 620;
		color: var(--success);
		white-space: nowrap;
	}

	.elevate-link {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 28px;
		padding: 0 8px;
		border-radius: var(--radius-sm);
		font-size: 10.5px;
		font-weight: 600;
		color: var(--accent-strong);
		background: var(--accent-soft);
		white-space: nowrap;
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.elevate-link:hover {
		background: var(--surface-active);
	}

	.foot-downloads {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		font-size: 10.5px;
		color: var(--text-3);
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}

	.github-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		height: 32px;
		padding: 0 11px;
		border-radius: 9px;
		border: 1px solid #0b0d12;
		background: #0b0d12;
		color: #fff;
		font-size: 10.5px;
		font-weight: 600;
		line-height: 1;
		white-space: nowrap;
		cursor: pointer;
		flex-shrink: 0;
		box-shadow: 0 3px 8px rgba(0, 0, 0, 0.16);
		transition:
			background var(--dur-fast) var(--ease-out),
			scale 0.18s var(--ease-out);
	}

	.github-btn:hover {
		background: #1f2937;
	}

	.github-btn:active {
		scale: 0.96;
	}

	.gh-mark {
		display: block;
		flex-shrink: 0;
		color: #fff;
	}

	.version-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		padding: 2px 0 0;
		font-size: 9.5px;
		color: var(--text-3);
		white-space: nowrap;
	}

	.main {
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
		position: relative;
	}

	.content {
		flex: 1;
		overflow-y: auto;
		overflow-x: hidden;
	}

	.page {
		max-width: var(--content-max);
		margin: 0 auto;
		padding: 4px 6px 48px;
		animation: pageIn var(--dur-slow) var(--ease-out);
	}

	.boot {
		height: 100%;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		color: var(--text-2);
		font-size: var(--text-body-sm);
	}

	.spinner {
		width: 16px;
		height: 16px;
		border-radius: 50%;
		border: 2px solid var(--hairline-strong);
		border-top-color: var(--accent);
		animation: spin 0.9s linear infinite;
	}

	.job-dock {
		position: absolute;
		left: 50%;
		bottom: 16px;
		translate: -50% 0;
		z-index: 40;
		display: flex;
		align-items: center;
		gap: 12px;
		max-width: min(540px, calc(100% - 40px));
		padding: 9px 14px;
		border-radius: 14px;
		font-size: var(--text-caption);
		color: var(--text-2);
	}

	.job-phase {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		min-width: 0;
		flex: 1 1 auto;
	}

	.sb-job-phase {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.pulse {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
		flex-shrink: 0;
		animation: pulse 1.2s ease-in-out infinite;
	}

	.job-progress {
		width: 170px;
		flex-shrink: 0;
	}

	@keyframes pageIn {
		from {
			opacity: 0;
			transform: translateY(6px);
		}
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@keyframes pulse {
		0%,
		100% {
			opacity: 0.4;
		}
		50% {
			opacity: 1;
		}
	}

	@media (max-width: 1040px) {
		.shell {
			grid-template-columns: 76px minmax(0, 1fr);
			gap: 12px;
			padding: 12px;
		}

		.sidebar {
			padding: 14px 8px 12px;
			border-radius: 24px;
		}

		.brand {
			justify-content: center;
			padding: 0 0 16px;
		}

		.brand-text,
		.nav-label,
		.admin-pill span,
		.elevate-link span,
		.foot-downloads,
		.github-btn span,
		.version-row {
			display: none;
		}

		.nav {
			align-items: center;
		}

		.nav-sep {
			width: 26px;
			margin: 6px auto;
		}

		.nav-btn {
			justify-content: center;
			padding: 0;
			width: 46px;
			height: 40px;
		}

		.nav-indicator {
			left: 4px;
			right: 4px;
		}

		.sidebar-foot {
			align-items: center;
			padding: 12px 0 0;
		}

		.foot-row {
			justify-content: center;
		}

		.admin-pill,
		.elevate-link {
			width: 34px;
			height: 34px;
			padding: 0;
			justify-content: center;
		}

		.github-btn {
			width: 34px;
			height: 34px;
			padding: 0;
		}

		.page {
			padding: 2px 0 44px;
		}
	}
</style>
