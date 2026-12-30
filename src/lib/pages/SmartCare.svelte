<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import StatTile from '../ui/StatTile.svelte';
	import ProgressRing from '../ui/ProgressRing.svelte';
	import JobProgress from '../ui/JobProgress.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import Icon from '../ui/Icon.svelte';
	import {
		cleanCleanup,
		getSystemStats,
		newJobId,
		scanCleanup,
		scanLeftovers,
		scanRegistry,
	} from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes, formatPercent, formatUptime } from '../format';
	import type {
		CleanupCategory,
		LeftoverItem,
		PageId,
		RegistryIssue,
		SystemStats,
	} from '../types';

	let { navigate }: { navigate: (page: PageId) => void } = $props();

	let stats = $state<SystemStats | null>(null);
	let scanning = $state(false);
	let cleaning = $state(false);
	let cancelled = $state(false);
	let currentJob = $state<string | null>(null);
	let scanStage = $state('Starting scan');
	let cleanupData = $state<CleanupCategory[] | null>(null);
	let leftovers = $state<LeftoverItem[]>([]);
	let registryIssues = $state<RegistryIssue[]>([]);
	let scanDone = $state(false);
	let confirmCleanOpen = $state(false);
	let cleanJobId = $state<string | null>(null);

	let systemDisk = $derived(
		stats?.disks.find((d) => d.mountPoint.toLowerCase().startsWith('c:')) ?? stats?.disks[0] ?? null,
	);

	let junkBytes = $derived(cleanupData?.reduce((sum, c) => sum + c.totalBytes, 0) ?? 0);
	let junkCount = $derived(cleanupData?.reduce((sum, c) => sum + c.items.length, 0) ?? 0);
	let safeJunkItems = $derived(
		cleanupData?.flatMap((c) => c.items).filter((i) => i.risk === 'safe' && !i.requiresAdmin) ?? [],
	);
	let safeJunkBytes = $derived(safeJunkItems.reduce((sum, i) => sum + i.bytes, 0));
	let leftoverBytes = $derived(leftovers.reduce((sum, i) => sum + i.bytes, 0));
	let registryAdminCount = $derived(registryIssues.filter((i) => i.requiresAdmin).length);

	let score = $derived.by(() => {
		if (!scanDone) return null;
		let value = 100;
		value -= Math.min(35, (junkBytes / (1.5 * 1024 ** 3)) * 35);
		value -= Math.min(25, leftovers.length * 3);
		value -= Math.min(15, registryIssues.length * 1.5);
		if (systemDisk && systemDisk.percent > 85) value -= 20;
		return Math.round(Math.max(0, Math.min(100, value)));
	});

	let scoreLabel = $derived(score === null ? '' : score >= 85 ? 'Looks clean' : score >= 60 ? 'Needs a tidy' : 'Needs care');

	onMount(() => {
		let alive = true;
		const load = async () => {
			try {
				const next = await getSystemStats();
				if (alive && next) stats = next;
			} catch {
				// Sampler may still be warming up.
			}
		};
		load();
		const timer = setInterval(load, 1200);
		return () => {
			alive = false;
			clearInterval(timer);
		};
	});

	async function scanAll() {
		if (scanning) return;
		scanning = true;
		cancelled = false;
		scanDone = false;
		cleanupData = null;
		leftovers = [];
		registryIssues = [];

		scanStage = 'Scanning temporary files and caches';
		let jobId = newJobId();
		currentJob = jobId;
		jobs.start(jobId, scanStage);
		try {
			const result = await scanCleanup(jobId);
			cleanupData = result.data;
		} catch (e) {
			toasts.error('Junk scan failed', String(e));
		} finally {
			jobs.finish(jobId);
		}
		if (cancelled) return finishCancelled();

		scanStage = 'Scanning leftover folders';
		jobId = newJobId();
		currentJob = jobId;
		jobs.start(jobId, scanStage);
		try {
			const result = await scanLeftovers(jobId);
			leftovers = result.data;
		} catch (e) {
			toasts.error('Leftover scan failed', String(e));
		} finally {
			jobs.finish(jobId);
		}
		if (cancelled) return finishCancelled();

		scanStage = 'Scanning registry entries';
		jobId = newJobId();
		currentJob = jobId;
		jobs.start(jobId, scanStage);
		try {
			const result = await scanRegistry(jobId);
			registryIssues = result.data;
		} catch (e) {
			toasts.error('Registry scan failed', String(e));
		} finally {
			jobs.finish(jobId);
		}
		if (cancelled) return finishCancelled();

		scanning = false;
		currentJob = null;
		scanDone = true;
	}

	function finishCancelled() {
		scanning = false;
		currentJob = null;
		scanDone = cleanupData !== null || leftovers.length > 0 || registryIssues.length > 0;
		toasts.info('Scan cancelled', 'Showing partial results.');
	}

	async function cleanSafeJunk() {
		if (cleaning || safeJunkItems.length === 0) return;
		cleaning = true;
		const items = [...safeJunkItems];
		const jobId = newJobId();
		cleanJobId = jobId;
		jobs.start(jobId, 'Moving safe junk to Purge Bin');
		try {
			const report = await cleanCleanup(items, stats?.isAdmin ?? false, jobId);
			const cleanedIds = new Set(report.movedIds);
			if (cleanupData) {
				cleanupData = cleanupData
					.map((cat) => {
						const remaining = cat.items.filter((i) => !cleanedIds.has(i.id));
						return {
							...cat,
							items: remaining,
							totalBytes: remaining.reduce((sum, i) => sum + i.bytes, 0),
						};
					})
					.filter((cat) => cat.items.length > 0);
			}
			toasts.success(
				`Moved ${report.deletedCount} item${report.deletedCount === 1 ? '' : 's'} to Purge Bin`,
				`${formatBytes(report.freedBytes)} freed${report.failedCount ? ` · ${report.failedCount} skipped` : ''}`,
				{ actionLabel: 'Open Purge Bin', onAction: () => navigate('purgebin') },
			);
			if (report.failedCount > 0) {
				toasts.warning('Some items were skipped', report.errors[0] ?? 'Files in use or access denied.');
			}
		} catch (e) {
			toasts.error('Cleanup failed', String(e));
		} finally {
			jobs.finish(jobId);
			if (cleanJobId === jobId) cleanJobId = null;
			cleaning = false;
		}
	}
</script>

<PageHeader
	title="Smart Care"
	subtitle="One scan for junk files, leftover folders and registry issues. Nothing is removed until you choose to clean it."
>
	<Button
		variant="primary"
		icon={scanning ? 'stop' : 'spark'}
		loading={scanning && !currentJob}
		onclick={scanning ? () => { cancelled = true; if (currentJob) jobs.cancel(currentJob); } : scanAll}
	>
		{scanning ? 'Cancel scan' : 'Scan this PC'}
	</Button>
</PageHeader>

<section class="bento">
	<div class="hero">
		<div class="hero-copy">
			<div class="hero-kicker"><Icon name="shield-check" size={15} /> Cleanup overview</div>
			<h2>
				{#if scanning}
					Checking your PC for clutter…
				{:else if score === null}
					Keep this PC fast and lean
				{:else if score >= 85}
					Your PC is in good shape
				{:else}
					Found a few things to tidy
				{/if}
			</h2>
			<p>
				{#if scanning}
					Scans run in the background and can be cancelled at any time.
				{:else if score === null}
					Start with one scan. Smart Care finds reclaimable junk, stale app folders, and registry entries that no longer point anywhere.
				{:else}
					{formatBytes(junkBytes)} of junk, {leftovers.length} leftover folder{leftovers.length === 1 ? '' : 's'} and {registryIssues.length} registry issue{registryIssues.length === 1 ? '' : 's'} found.
				{/if}
			</p>
			<div class="hero-actions">
				{#if score !== null && safeJunkItems.length > 0}
					<Button variant="primary" icon="cleanup" loading={cleaning} onclick={() => (confirmCleanOpen = true)}>
						Clean safe junk · {formatBytes(safeJunkBytes)}
					</Button>
				{:else}
					<Button variant="primary" icon="spark" loading={scanning} onclick={scanning ? () => { cancelled = true; if (currentJob) jobs.cancel(currentJob); } : scanAll}>
						{scanning ? 'Scanning…' : score === null ? 'Run first scan' : 'Scan again'}
					</Button>
				{/if}
				{#if score !== null}
					<Button variant="hero" icon="cleanup" onclick={() => navigate('cleanup')}>
						Open Cleanup
					</Button>
				{/if}
			</div>
		</div>
		<div class="hero-visual" aria-hidden="true">
			<span class="orb orb-a decorative"></span>
			<span class="orb orb-b decorative"></span>
			<ProgressRing value={score ?? 0} size={152} stroke={11}>
				{#if score !== null}
					<span class="ring-value">{score}</span>
					<span class="ring-label">{scoreLabel}</span>
				{:else}
					<Icon name="spark" size={24} />
					<span class="ring-label">Ready</span>
				{/if}
			</ProgressRing>
		</div>
	</div>

	<div class="stat-stack">
		<StatTile
			label="CPU usage"
			value={stats ? formatPercent(stats.cpu.usage) : '—'}
			sub={stats ? `${stats.cpu.cores} cores · ${stats.cpu.brand.split('@')[0].trim()}` : 'Waiting for sampler'}
			icon="cpu"
			tone={stats && stats.cpu.usage > 85 ? 'danger' : stats && stats.cpu.usage > 65 ? 'warning' : 'default'}
		/>
		<StatTile
			label="Memory"
			value={stats ? formatPercent(stats.memory.percent) : '—'}
			sub={stats ? `${formatBytes(stats.memory.available)} available of ${formatBytes(stats.memory.total)}` : 'Waiting for sampler'}
			icon="memory"
			tone={stats && stats.memory.percent > 90 ? 'danger' : stats && stats.memory.percent > 75 ? 'warning' : 'default'}
		/>
		<StatTile
			label="System disk free"
			value={systemDisk ? formatBytes(systemDisk.free) : '—'}
			sub={systemDisk ? `${systemDisk.name || systemDisk.mountPoint} · ${formatPercent(100 - systemDisk.percent)} free` : 'Waiting for sampler'}
			icon="disk"
			tone={systemDisk && systemDisk.percent > 90 ? 'danger' : systemDisk && systemDisk.percent > 80 ? 'warning' : 'default'}
		/>
		<StatTile
			label="Uptime"
			value={stats ? formatUptime(stats.uptimeSecs) : '—'}
			sub={stats ? stats.hostname || stats.osName : 'Waiting for sampler'}
			icon="clock"
		/>
	</div>
</section>

{#if scanning || currentJob}
	<div class="scan-progress">
		<JobProgress jobId={currentJob} fallbackPhase={scanStage} onCancel={() => (cancelled = true)} />
	</div>
{/if}
{#if cleaning || cleanJobId}
	<div class="scan-progress">
		<JobProgress jobId={cleanJobId} fallbackPhase="Moving safe junk to Purge Bin" />
	</div>
{/if}

{#if scanDone}
	<section class="results">
		<div class="section-head">
			<h2>Scan results</h2>
			<span class="section-note">Review before cleaning · cleaned items can be restored from the Purge Bin</span>
		</div>
		<div class="result-grid">
			<Card>
				<div class="result-top">
					<span class="result-icon"><Icon name="cleanup" size={18} /></span>
					<span class="result-title">Junk files</span>
				</div>
				<div class="result-value tabular">{formatBytes(junkBytes)}</div>
				<div class="result-meta">
					{junkCount} item{junkCount === 1 ? '' : 's'} · {safeJunkItems.length} safe to clean
				</div>
				<Button variant="soft" trailingIcon="chevron-right" onclick={() => navigate('cleanup')}>
					Review cleanup
				</Button>
			</Card>

			<Card>
				<div class="result-top">
					<span class="result-icon"><Icon name="folder" size={18} /></span>
					<span class="result-title">Leftover folders</span>
				</div>
				<div class="result-value tabular">{leftovers.length}</div>
				<div class="result-meta">
					{formatBytes(leftoverBytes)} in folders with no installed app match
				</div>
				<Button variant="soft" trailingIcon="chevron-right" onclick={() => navigate('applications')}>
					Review leftovers
				</Button>
			</Card>

			<Card>
				<div class="result-top">
					<span class="result-icon"><Icon name="registry" size={18} /></span>
					<span class="result-title">Registry issues</span>
				</div>
				<div class="result-value tabular">{registryIssues.length}</div>
				<div class="result-meta">
					{registryAdminCount} need administrator rights · backup created before changes
				</div>
				<Button variant="soft" trailingIcon="chevron-right" onclick={() => navigate('registry')}>
					Review registry
				</Button>
			</Card>
		</div>
	</section>
{:else if !scanning}
	<section class="checks">
		<div class="section-head">
			<h2>What Smart Care checks</h2>
		</div>
		<div class="check-grid">
			<Card>
				<span class="check-icon"><Icon name="cleanup" size={17} /></span>
				<div>
					<h3>System junk & caches</h3>
					<p>Temp files, browser caches, update leftovers and shader caches that can be regenerated.</p>
				</div>
			</Card>
			<Card>
				<span class="check-icon"><Icon name="folder" size={17} /></span>
				<div>
					<h3>Leftover folders</h3>
					<p>Folders in AppData and Program Files that no longer match any installed application.</p>
				</div>
			</Card>
			<Card>
				<span class="check-icon"><Icon name="registry" size={17} /></span>
				<div>
					<h3>Broken registry entries</h3>
					<p>Uninstall entries, startup items and App Paths that point to files that no longer exist.</p>
				</div>
			</Card>
		</div>
	</section>
{/if}

<Dialog
	open={confirmCleanOpen}
	title="Move safe junk to the Purge Bin?"
	message={`${safeJunkItems.length} item${safeJunkItems.length === 1 ? '' : 's'} (${formatBytes(safeJunkBytes)}) will be moved to the Purge Bin. They stay restorable until the bin is emptied.`}
	confirmLabel="Move to Purge Bin"
	onCancel={() => (confirmCleanOpen = false)}
	onConfirm={() => {
		confirmCleanOpen = false;
		cleanSafeJunk();
	}}
/>

<style>
	.bento {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		margin-bottom: var(--space-6);
	}

	.hero {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-6);
		min-height: 236px;
		padding: 26px 30px;
		border-radius: var(--radius-xl);
		border: 1px solid var(--hero-hairline);
		background:
			radial-gradient(120% 140% at 12% 0%, var(--hero-glow-1) 0%, transparent 55%),
			radial-gradient(100% 110% at 92% 8%, var(--hero-glow-2) 0%, transparent 52%),
			linear-gradient(180deg, var(--hero-from) 0%, var(--hero-to) 100%);
		color: var(--hero-text);
		overflow: hidden;
	}

	.hero-copy {
		position: relative;
		z-index: 1;
		flex: 1;
		min-width: 0;
		max-width: 600px;
	}

	.hero-kicker {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: var(--text-small);
		font-weight: 500;
		color: var(--hero-muted);
		margin-bottom: 10px;
	}

	.hero h2 {
		font-size: var(--text-h1);
		line-height: 1.16;
		font-weight: 600;
		letter-spacing: -0.025em;
	}

	.hero p {
		margin-top: 10px;
		font-size: var(--text-body);
		line-height: 1.55;
		color: var(--hero-muted);
	}

	.hero-actions {
		display: flex;
		gap: var(--space-2);
		margin-top: 20px;
		flex-wrap: wrap;
	}

	.hero-visual {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		width: 176px;
		height: 176px;
	}

	.orb {
		position: absolute;
		border-radius: 50%;
		pointer-events: none;
	}

	.orb-a {
		width: 170px;
		height: 170px;
		background: radial-gradient(circle at 35% 30%, rgba(140, 193, 255, 0.4), rgba(90, 167, 255, 0.05) 68%);
	}

	.orb-b {
		width: 90px;
		height: 90px;
		right: -22px;
		bottom: -12px;
		background: radial-gradient(circle at 40% 35%, rgba(120, 210, 255, 0.28), transparent 70%);
	}

	.hero-visual :global(.ring) {
		position: relative;
		z-index: 1;
	}

	.hero-visual :global(circle:first-child) {
		stroke: rgba(255, 255, 255, 0.14);
	}

	.hero-visual :global(.arc) {
		stroke: var(--accent-strong);
	}

	.ring-value {
		font-size: 34px;
		font-weight: 600;
		line-height: 36px;
		letter-spacing: -0.02em;
		color: var(--hero-text);
		font-variant-numeric: tabular-nums;
	}

	.ring-label {
		margin-top: 2px;
		font-size: var(--text-caption);
		color: var(--hero-muted);
	}

	.stat-stack {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--space-3);
	}

	.stat-stack :global(.tile) {
		height: 100%;
	}

	.scan-progress {
		margin-bottom: var(--space-6);
	}

	.section-head {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-4);
		margin-bottom: var(--space-3);
		flex-wrap: wrap;
	}

	.section-head h2 {
		font-size: var(--text-h3);
		font-weight: 600;
		letter-spacing: -0.01em;
	}

	.section-note {
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.result-grid {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: var(--space-4);
		margin-bottom: var(--space-6);
	}

	.result-grid :global(.card) {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 20px;
	}

	.result-top {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.result-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border-radius: 10px;
		background: var(--accent-soft);
		color: var(--accent);
	}

	.result-title {
		font-size: var(--text-body-sm);
		font-weight: 500;
		color: var(--text-2);
	}

	.result-value {
		margin-top: 8px;
		font-size: var(--text-h1);
		font-weight: 600;
		letter-spacing: -0.02em;
		line-height: 1;
	}

	.result-meta {
		flex: 1;
		font-size: var(--text-small);
		color: var(--text-3);
		margin-bottom: 10px;
		min-height: 36px;
	}

	.result-grid :global(.btn) {
		justify-content: space-between;
		width: 100%;
	}

	.check-grid {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: var(--space-4);
	}

	.check-grid :global(.card) {
		display: flex;
		gap: 12px;
		align-items: flex-start;
		padding: 18px;
	}

	.check-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 34px;
		height: 34px;
		border-radius: 10px;
		background: var(--surface-2);
		color: var(--accent);
		flex-shrink: 0;
	}

	.check-grid h3 {
		font-size: var(--text-body);
		font-weight: 600;
		margin-bottom: 3px;
	}

	.check-grid p {
		font-size: var(--text-small);
		color: var(--text-2);
		line-height: 1.5;
	}

	@media (max-width: 900px) {
		.stat-stack,
		.result-grid,
		.check-grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.hero {
			flex-wrap: wrap;
			min-height: 0;
		}

		.hero-visual {
			width: 142px;
			height: 142px;
		}

		.hero-visual :global(.ring) {
			transform: scale(0.9);
		}
	}
</style>
