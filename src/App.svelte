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

	function navigate(page: PageId) {
		activePage = page;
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
			activePage = 'settings';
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
				class="nav-indicator"
				style={`transform: translateY(${indicatorTop}px); height: ${indicatorHeight}px`}
				aria-hidden="true"
			></span>
			{#each NAV as item (item.id)}
				{#if item.group === 'utility' && item.id === 'purgebin'}
					<div class="nav-spacer" aria-hidden="true"></div>
				{/if}
				<button
					type="button"
					class={`nav-btn${activePage === item.id ? ' active' : ''}`}
					data-active={activePage === item.id ? 'true' : 'false'}
					aria-current={activePage === item.id ? 'page' : undefined}
					title={item.label}
					onclick={() => navigate(item.id)}
				>
					<Icon name={item.icon} size={19} />
					<span class="nav-label">{item.label}</span>
				</button>
			{/each}
		</nav>

		<div class="sidebar-foot">
			<div class="foot-status">
				<span class={`dot${isAdmin ? ' admin' : ''}`}></span>
				<span>{isAdmin ? 'Administrator' : 'Standard user'}</span>
			</div>
			<span class="foot-downloads" title="Total downloads of Revive PC Cleaner GitHub releases">
				<Icon name="download" size={12} />
				<span>{downloads !== null ? downloads.toLocaleString() : '—'}</span>
			</span>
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

		<footer class="statusbar">
			<div class="sb-left">
				{#if isAdmin}
					<span class="sb-admin"><Icon name="shield-check" size={13} /> Administrator</span>
				{:else}
					<button type="button" class="sb-elevate" onclick={runElevated} title="Restart with administrator rights">
						<Icon name="shield" size={13} /> Run as administrator
					</button>
				{/if}
			</div>
			<div class="sb-center">
				{#if activeJob}
					<span class="sb-job">
						<span class="pulse"></span>
						<span class="sb-job-phase">{activeJob.phase}</span>
					</span>
					<div class="sb-progress">
						<ProgressBar value={activeJobPct} height={3} />
					</div>
				{/if}
			</div>
			<div class="sb-right">
				<button
					type="button"
					class="star-btn"
					title="Open the Revive PC Cleaner GitHub repository and give it a star"
					onclick={() => openRepo().catch((e) => toasts.error('Could not open GitHub', String(e)))}
				>
					<svg class="gh-mark" viewBox="0 0 24 24" width="15" height="15" aria-hidden="true">
						<path
							fill="currentColor"
							d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.58.11.79-.25.79-.56v-2.01c-3.2.7-3.87-1.54-3.87-1.54-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.71.08-.71 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.7 1.26 3.36.96.1-.75.4-1.26.73-1.55-2.55-.29-5.23-1.28-5.23-5.68 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.18 1.18a11.04 11.04 0 0 1 5.79 0c2.21-1.49 3.18-1.18 3.18-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.83 1.19 3.09 0 4.41-2.69 5.38-5.25 5.67.41.36.78 1.06.78 2.14v3.17c0 .31.21.68.8.56C20.21 21.39 23.5 17.08 23.5 12 23.5 5.65 18.35.5 12 .5Z"
						/>
					</svg>
					<span>Give Star on GitHub</span>
				</button>
				<span class="mono">v{__APP_VERSION__}</span>
			</div>
		</footer>
	</div>

	<ToastStack />
</div>

<style>
	.shell {
		display: grid;
		grid-template-columns: var(--sidebar-width) minmax(0, 1fr);
		height: 100%;
		background: var(--canvas);
	}

	.sidebar {
		display: flex;
		flex-direction: column;
		background: var(--surface-1);
		border-right: 1px solid var(--hairline);
		min-height: 0;
	}

	.brand {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 16px 16px 12px;
	}

	.brand-mark {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border-radius: 10px;
		overflow: hidden;
		flex-shrink: 0;
		box-shadow: 0 4px 12px rgba(92, 76, 255, 0.28);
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
		min-width: 0;
	}

	.brand-name {
		font-size: var(--text-body);
		font-weight: 600;
		line-height: 18px;
		letter-spacing: -0.01em;
		white-space: nowrap;
	}

	.brand-sub {
		font-size: 10px;
		color: var(--text-3);
		line-height: 13px;
		white-space: normal;
		overflow-wrap: anywhere;
	}

	.nav {
		position: relative;
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 4px;
		padding: 8px;
		overflow-y: auto;
		overflow-x: hidden;
	}

	.nav-spacer {
		flex: 1;
		min-height: 12px;
	}

	.nav-indicator {
		position: absolute;
		top: 0;
		left: 8px;
		right: 8px;
		border-radius: 10px;
		background: var(--accent-soft);
		border: 1px solid rgba(90, 167, 255, 0.22);
		pointer-events: none;
		transition:
			transform var(--dur-base) var(--ease-out),
			height var(--dur-base) var(--ease-out);
	}

	.nav-btn {
		position: relative;
		display: flex;
		align-items: center;
		gap: 10px;
		height: 40px;
		padding: 0 10px;
		border-radius: 10px;
		color: var(--text-2);
		font-size: var(--text-body-sm);
		font-weight: 500;
		width: 100%;
		flex-shrink: 0;
		transition: color var(--dur-fast) var(--ease-out);
	}

	.nav-btn:hover {
		color: var(--text);
	}

	.nav-btn.active {
		color: var(--text);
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
		padding: 12px 16px;
		border-top: 1px solid var(--hairline);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.sb-right {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 10px;
		min-width: 0;
		flex-shrink: 0;
	}

	.star-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		height: 24px;
		padding: 0 11px;
		border-radius: 7px;
		border: 1px solid #0b0d12;
		background: #0b0d12;
		color: #fff;
		font-size: 11px;
		font-weight: 600;
		line-height: 1;
		letter-spacing: 0.005em;
		white-space: nowrap;
		cursor: pointer;
		flex-shrink: 0;
		box-shadow: 0 2px 6px rgba(0, 0, 0, 0.18);
		transition: background 0.15s ease, border-color 0.15s ease, transform 0.15s ease;
	}

	.star-btn:hover {
		background: #1f2937;
		border-color: #1f2937;
		color: #fff;
		transform: translateY(-1px);
	}

	.star-btn:active {
		transform: translateY(0);
	}

	.star-btn .gh-mark {
		display: block;
		flex-shrink: 0;
		color: #fff;
	}

	.star-btn:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}

	.foot-downloads {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		font-size: var(--text-caption);
		color: var(--text-3);
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}

	.foot-status {
		display: flex;
		align-items: center;
		gap: 7px;
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
	}

	.dot {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--text-3);
		flex-shrink: 0;
	}

	.dot.admin {
		background: var(--success);
		box-shadow: 0 0 0 3px var(--success-soft);
	}

	.main {
		display: flex;
		flex-direction: column;
		min-width: 0;
		min-height: 0;
	}

	.content {
		flex: 1;
		overflow-y: auto;
		overflow-x: hidden;
	}

	.page {
		max-width: var(--content-max);
		margin: 0 auto;
		padding: var(--space-6) var(--space-9) var(--space-12);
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

	.statusbar {
		height: var(--statusbar-height);
		display: grid;
		grid-template-columns: 1fr auto 1fr;
		align-items: center;
		gap: var(--space-3);
		padding: 0 12px;
		background: var(--surface-1);
		border-top: 1px solid var(--hairline);
		font-size: var(--text-caption);
		color: var(--text-3);
		flex-shrink: 0;
	}

	.sb-left {
		min-width: 0;
		display: flex;
		align-items: center;
	}

	.sb-admin {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		color: var(--success);
	}

	.sb-elevate {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		padding: 3px 7px;
		border-radius: var(--radius-sm);
		color: var(--text-3);
		font-size: var(--text-caption);
		transition:
			background-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out);
	}

	.sb-elevate:hover {
		background: var(--surface-hover);
		color: var(--accent-strong);
	}

	.sb-center {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}

	.sb-job {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
		max-width: 300px;
	}

	.sb-job-phase {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		color: var(--text-2);
	}

	.sb-progress {
		width: 100px;
	}

	.pulse {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
		flex-shrink: 0;
		animation: pulse 1.2s ease-in-out infinite;
	}

	.sb-right {
		display: flex;
		justify-content: flex-end;
	}

	@keyframes pageIn {
		from {
			opacity: 0;
			transform: translateY(4px);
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

	@media (max-width: 1000px) {
		.shell {
			grid-template-columns: 72px minmax(0, 1fr);
		}

		.brand {
			justify-content: center;
			padding: 16px 8px 12px;
		}

		.brand-text,
		.nav-label,
		.foot-status span:last-child {
			display: none;
		}

		.nav-btn {
			justify-content: center;
			padding: 0;
		}

		.sidebar-foot {
			display: flex;
			justify-content: center;
			padding: 12px 8px;
		}

		.foot-downloads {
			display: none;
		}

		.page {
			padding: var(--space-6) var(--space-6) var(--space-12);
		}
	}
</style>
