<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '../ui/Button.svelte';
	import StatTile from '../ui/StatTile.svelte';
	import JobProgress from '../ui/JobProgress.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import Icon from '../ui/Icon.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import reviveIcon from '../../assets/revive-icon.png';
	import {
		cleanCleanup,
		getSystemStats,
		newJobId,
		scanCleanup,
		scanLeftovers,
		scanRegistry,
	} from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { settings } from '../stores/settings.svelte';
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

	let activeScanJob = $derived(scanning && currentJob ? jobs.active[currentJob] : undefined);
	let scanPct = $derived(
		activeScanJob && activeScanJob.total && activeScanJob.total > 0
			? Math.min(100, (activeScanJob.current / activeScanJob.total) * 100)
			: null,
	);
	let orbPct = $derived(scanDone ? (score ?? 0) : scanning ? (scanPct ?? 28) : 0);
	let orbLabel = $derived(scanning ? 'Scanning' : scanDone ? `${score ?? '—'} · ${scoreLabel}` : 'Ready');

	let heroTitle = $derived.by(() => {
		if (scanning) return 'Checking your PC for clutter…';
		if (score === null) return 'Keep this PC fast and light.';
		if (score >= 85) return 'Your PC is in good shape.';
		if (score >= 60) return 'Found a few things to tidy.';
		return 'A few things need care.';
	});

	let heroCopy = $derived.by(() => {
		if (scanning) return 'Smart Care is sweeping caches, leftover folders and registry references in the background. You can cancel at any time.';
		if (score === null) return 'One scan checks caches, leftover folders and broken registry entries, then lets you choose what leaves.';
		return `${formatBytes(junkBytes)} of junk, ${leftovers.length} leftover folder${leftovers.length === 1 ? '' : 's'} and ${registryIssues.length} registry issue${registryIssues.length === 1 ? '' : 's'} found.`;
	});

	function updateTaskbarMetric(metric: 'showCpu' | 'showNetwork', value: boolean) {
		settings.update({
			taskbarMetrics: { ...settings.value.taskbarMetrics, [metric]: value },
		});
	}

	function cancelScan() {
		cancelled = true;
		if (currentJob) jobs.cancel(currentJob);
	}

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

<div class="smartcare">
	<header class="topbar">
		<div class="headline">
			<span class="crumb"><Icon name="smartcare" size={13} /> Cleanup overview</span>
			<h1>Smart Care</h1>
			<p>Cleanup, storage and live health in one place. Nothing is removed until you confirm.</p>
		</div>
		<div class="top-actions">
			<span class="status-chip">
				<span class={`status-chip-dot${scanning ? ' scanning' : ''}`}></span>
				{scanning ? 'Scanning' : scanDone ? 'Scan complete' : 'System ready'}
			</span>
		</div>
	</header>

	<section class={`hero${scanning ? ' scanning' : ''}`} aria-labelledby="smartcare-hero-title">
		<div class="hero-copy">
			<div class="pill-row">
				<span class="eyebrow-pill"><Icon name="smartcare" size={13} /> Smart scan</span>
				<span class="muted-meta">Runs locally · nothing uploaded</span>
			</div>
			<h2 id="smartcare-hero-title">{heroTitle}</h2>
			<p>{heroCopy}</p>
			<div class="scan-row">
				<Button
					variant={scanning ? 'secondary' : 'primary'}
					icon={scanning ? 'stop' : 'scan'}
					onclick={scanning ? cancelScan : scanAll}
				>
					{scanning ? 'Cancel scan' : score === null ? 'Run smart scan' : 'Scan again'}
				</Button>
				<div class="scan-status" role="status" aria-live="polite">
					<span class="status-dot" aria-hidden="true"></span>
					<span>{scanning ? scanStage : scanDone ? 'Scan complete. Review what to clean.' : 'Ready when you are'}</span>
				</div>
			</div>
		</div>
		<div class="orb-wrap" aria-hidden="true">
			<span class="spark s1"></span><span class="spark s2"></span><span class="spark s3"></span><span class="spark s4"></span>
			<div class="scan-orb" style={`--orb-p:${orbPct}`}>
				<div class="orb-core">
					<img src={reviveIcon} alt="" />
					<span class="orb-label">{orbLabel}</span>
				</div>
			</div>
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

	<section class="stats" aria-label="System vitals">
		<StatTile
			label="CPU usage"
			value={stats ? formatPercent(stats.cpu.usage) : '—'}
			sub={stats ? `${stats.cpu.cores} cores · ${stats.cpu.brand.split('@')[0].trim()}` : 'Waiting for sampler'}
			icon="cpu"
			tone={stats && stats.cpu.usage > 85 ? 'danger' : stats && stats.cpu.usage > 65 ? 'warning' : 'default'}
			progress={stats ? stats.cpu.usage : null}
			meterTone="accent"
		/>
		<StatTile
			label="Memory"
			value={stats ? formatPercent(stats.memory.percent) : '—'}
			sub={stats ? `${formatBytes(stats.memory.available)} available of ${formatBytes(stats.memory.total)}` : 'Waiting for sampler'}
			icon="memory"
			tone={stats && stats.memory.percent > 90 ? 'danger' : stats && stats.memory.percent > 75 ? 'warning' : 'default'}
			progress={stats ? stats.memory.percent : null}
			meterTone="cyan"
			tint="lavender"
		/>
		<StatTile
			label="System disk free"
			value={systemDisk ? formatBytes(systemDisk.free) : '—'}
			sub={systemDisk ? `${systemDisk.name || systemDisk.mountPoint} · ${formatPercent(100 - systemDisk.percent)} free` : 'Waiting for sampler'}
			icon="disk"
			tone={systemDisk && systemDisk.percent > 90 ? 'danger' : systemDisk && systemDisk.percent > 80 ? 'warning' : 'default'}
			progress={systemDisk ? 100 - systemDisk.percent : null}
			meterTone="green"
		/>
		<StatTile
			label="Uptime"
			value={stats ? formatUptime(stats.uptimeSecs) : '—'}
			sub={stats ? stats.hostname || stats.osName : 'Waiting for sampler'}
			icon="clock"
		/>
	</section>

	<div class="lower">
		<section class="panel" aria-labelledby="groups-title">
			<div class="panel-head">
				<div>
					<h3 id="groups-title">Cleanup groups</h3>
					<p>Nothing is removed until you confirm. Cleaned items land in the Purge Bin first.</p>
				</div>
				<span class="local-chip"><Icon name="lock" size={11} /> Local only</span>
			</div>

			{#if scanDone}
				<div class="results-head">
					<span>Found {formatBytes(junkBytes)} across {junkCount} item{junkCount === 1 ? '' : 's'}</span>
					<span class="result-chip">{registryIssues.length} registry issue{registryIssues.length === 1 ? '' : 's'} flagged</span>
				</div>
				<div class="cat-list">
					<button type="button" class="cat-row" onclick={() => navigate('cleanup')}>
						<span class="row-icon"><Icon name="cleanup" size={16} /></span>
						<span class="row-copy">
							<strong>System junk &amp; caches</strong>
							<small>{junkCount} item{junkCount === 1 ? '' : 's'} · {safeJunkItems.length} safe to clean</small>
						</span>
						<span class="cat-size tabular">{formatBytes(junkBytes)}</span>
						<span class="row-arrow" aria-hidden="true"><Icon name="chevron-right" size={14} /></span>
					</button>
					<button type="button" class="cat-row" onclick={() => navigate('applications')}>
						<span class="row-icon"><Icon name="folder" size={16} /></span>
						<span class="row-copy">
							<strong>Leftover folders</strong>
							<small>{leftovers.length} folder{leftovers.length === 1 ? '' : 's'} with no installed app match</small>
						</span>
						<span class="cat-size tabular">{formatBytes(leftoverBytes)}</span>
						<span class="row-arrow" aria-hidden="true"><Icon name="chevron-right" size={14} /></span>
					</button>
					<button type="button" class="cat-row" onclick={() => navigate('registry')}>
						<span class="row-icon"><Icon name="registry" size={16} /></span>
						<span class="row-copy">
							<strong>Broken registry entries</strong>
							<small>{registryAdminCount} need administrator rights · backup created before changes</small>
						</span>
						<span class="cat-size tabular">{registryIssues.length} issue{registryIssues.length === 1 ? '' : 's'}</span>
						<span class="row-arrow" aria-hidden="true"><Icon name="chevron-right" size={14} /></span>
					</button>
				</div>
				<div class="results-foot">
					<div class="total-line">
						<span class="muted">Safe junk ready to clean</span>
						<strong class="total-value tabular">{formatBytes(safeJunkBytes)}</strong>
					</div>
					<Button
						variant="primary"
						icon="cleanup"
						loading={cleaning}
						disabled={safeJunkItems.length === 0}
						onclick={() => (confirmCleanOpen = true)}
					>
						Clean safe junk
					</Button>
				</div>
			{:else}
				<div class="ghost-list">
					<div class="ghost-row">
						<span class="row-icon"><Icon name="cleanup" size={16} /></span>
						<span class="row-copy">
							<strong>System junk &amp; caches</strong>
							<small>Temp files, browser caches, update leftovers and shader caches</small>
						</span>
						<span class="ghost-size">{scanning ? 'Scanning' : 'Awaiting scan'}</span>
					</div>
					<div class="ghost-row">
						<span class="row-icon"><Icon name="folder" size={16} /></span>
						<span class="row-copy">
							<strong>Leftover folders</strong>
							<small>Stale app folders in AppData and Program Files</small>
						</span>
						<span class="ghost-size">{scanning ? 'Scanning' : 'Awaiting scan'}</span>
					</div>
					<div class="ghost-row">
						<span class="row-icon"><Icon name="registry" size={16} /></span>
						<span class="row-copy">
							<strong>Broken registry entries</strong>
							<small>Uninstall entries, startup items and App Paths pointing nowhere</small>
						</span>
						<span class="ghost-size">{scanning ? 'Scanning' : 'Awaiting scan'}</span>
					</div>
				</div>
				<p class="ghost-note"><Icon name="lock" size={12} /> Runs entirely on this PC. No account, no telemetry.</p>
			{/if}
		</section>

		<section class="panel prefs" aria-labelledby="prefs-title">
			<div class="panel-head">
				<div>
					<h3 id="prefs-title">Quick preferences</h3>
					<p>Small choices that apply across the app, saved instantly.</p>
				</div>
			</div>
			<div class="pref-list">
				<div class="pref-row">
					<div class="pref-copy"><strong>Launch at Windows start-up</strong><span>Start quietly after you sign in</span></div>
					<Toggle
						checked={settings.value.launchAtStartup}
						onChange={(value) => settings.update({ launchAtStartup: value })}
						label="Launch at Windows start-up"
					/>
				</div>
				<div class="pref-row">
					<div class="pref-copy"><strong>Taskbar monitor</strong><span>Keeping it on also keeps the app in the tray when you close the window</span></div>
					<Toggle
						checked={settings.value.taskbarEnabled}
						onChange={(value) => settings.update({ taskbarEnabled: value })}
						label="Taskbar monitor"
					/>
				</div>
				<div class="pref-row">
					<div class="pref-copy"><strong>Show CPU on monitor</strong><span>Include CPU usage in the compact overlay</span></div>
					<Toggle
						checked={settings.value.taskbarMetrics.showCpu}
						onChange={(value) => updateTaskbarMetric('showCpu', value)}
						label="Show CPU on monitor"
					/>
				</div>
				<div class="pref-row">
					<div class="pref-copy"><strong>Show network speed</strong><span>Upload and download rates on the monitor</span></div>
					<Toggle
						checked={settings.value.taskbarMetrics.showNetwork}
						onChange={(value) => updateTaskbarMetric('showNetwork', value)}
						label="Show network speed"
					/>
				</div>
			</div>
			<div class="pref-foot">
				<span><Icon name="shield" size={12} /> Everything stays local.</span>
				<button type="button" class="pref-link" onclick={() => navigate('settings')}>All settings <Icon name="chevron-right" size={12} /></button>
			</div>
		</section>
	</div>
</div>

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
	.smartcare {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.topbar {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: 16px;
		flex-wrap: wrap;
		padding: 4px 4px 2px;
	}

	.headline {
		min-width: 0;
	}

	.crumb {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 10.5px;
		font-weight: 620;
		color: var(--accent);
	}

	.headline h1 {
		margin: 5px 0 4px;
		font-size: clamp(25px, 2.4vw, 31px);
		line-height: 1.1;
		letter-spacing: -0.035em;
		font-weight: 680;
	}

	.headline p {
		margin: 0;
		color: var(--text-2);
		font-size: 12px;
	}

	.top-actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		justify-content: flex-end;
	}

	.status-chip {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 30px;
		padding: 0 11px;
		border-radius: 10px;
		background: var(--surface-1);
		border: 1px solid var(--card-border);
		backdrop-filter: blur(14px);
		-webkit-backdrop-filter: blur(14px);
		font-size: 10.5px;
		font-weight: 620;
		color: var(--success);
		white-space: nowrap;
	}

	.status-chip-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--success);
		box-shadow: 0 0 0 3px var(--success-soft);
	}

	.status-chip-dot.scanning {
		background: var(--accent);
		box-shadow: 0 0 0 3px var(--accent-soft);
		animation: pulse 1.2s ease-in-out infinite;
	}

	.hero {
		position: relative;
		display: grid;
		grid-template-columns: minmax(0, 1.08fr) minmax(230px, 0.92fr);
		gap: 18px;
		align-items: center;
		min-height: 268px;
		padding: 26px 28px;
		border-radius: var(--radius-2xl);
		background: var(--hero-card-bg), var(--surface-1);
		backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		-webkit-backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		border: 1px solid var(--card-border);
		box-shadow: var(--card-shadow);
		overflow: hidden;
	}

	.hero::before {
		content: '';
		position: absolute;
		width: 360px;
		height: 360px;
		right: -60px;
		top: -160px;
		border-radius: 50%;
		background: radial-gradient(circle at 40% 40%, var(--accent-soft), transparent 68%);
		pointer-events: none;
	}

	:global([data-profile='low']) .hero,
	:global([data-profile='low']) .panel {
		background: var(--surface-solid);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}

	.hero-copy {
		position: relative;
		z-index: 1;
		min-width: 0;
	}

	.pill-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 10px;
		margin-bottom: 13px;
	}

	.eyebrow-pill {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 26px;
		padding: 0 10px;
		border-radius: 9px;
		background: var(--accent-soft);
		color: var(--accent-strong);
		font-size: 10.5px;
		font-weight: 650;
	}

	.muted-meta {
		font-size: 10.5px;
		color: var(--text-3);
	}

	.hero h2 {
		margin: 0 0 10px;
		font-size: clamp(31px, 3.2vw, 41px);
		line-height: 1.03;
		letter-spacing: -0.045em;
		font-weight: 700;
	}

	.hero p {
		margin: 0;
		max-width: 46ch;
		color: var(--text-2);
		font-size: 12.5px;
		line-height: 1.55;
	}

	.scan-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 12px;
		margin-top: 20px;
	}

	.scan-status {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-height: 30px;
		max-width: 245px;
		color: var(--text-3);
		font-size: 10.5px;
		line-height: 1.35;
	}

	.status-dot {
		width: 5px;
		height: 5px;
		border-radius: 50%;
		background: var(--success);
		flex: none;
	}

	.hero.scanning .status-dot {
		background: var(--accent);
		animation: pulse 1s ease-in-out infinite;
	}

	.orb-wrap {
		position: relative;
		display: grid;
		place-items: center;
		min-height: 220px;
		z-index: 1;
	}

	.scan-orb {
		width: 196px;
		height: 196px;
		border-radius: 50%;
		position: relative;
		display: grid;
		place-items: center;
		background: conic-gradient(from -90deg, var(--accent) calc(var(--orb-p, 0) * 1%), var(--orb-track) 0);
		box-shadow:
			inset 0 0 0 1px var(--card-border),
			0 22px 44px -26px var(--accent-glow);
		transition: scale 0.35s cubic-bezier(0.2, 0.9, 0.2, 1);
	}

	.scan-orb::before {
		content: '';
		position: absolute;
		inset: 10px;
		border-radius: 50%;
		background: var(--orb-core);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.95),
			inset 0 -14px 24px rgba(171, 158, 255, 0.18);
	}

	.orb-core {
		position: relative;
		z-index: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
	}

	.orb-core img {
		width: 86px;
		height: 86px;
		object-fit: contain;
		border-radius: 24px;
		filter: drop-shadow(0 14px 20px rgba(52, 33, 175, 0.36));
	}

	.orb-label {
		display: inline-flex;
		align-items: center;
		height: 20px;
		padding: 0 9px;
		border-radius: 7px;
		background: var(--surface-hover);
		border: 1px solid var(--card-border);
		font-size: 9.5px;
		font-weight: 650;
		color: var(--accent-strong);
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
		box-shadow: 0 3px 8px -4px var(--accent-glow);
	}

	.hero.scanning .scan-orb {
		animation: orbBreathe 2.2s ease-in-out infinite;
	}

	.hero.scanning .orb-core img {
		animation: iconFloat 1.8s ease-in-out infinite;
	}

	@keyframes orbBreathe {
		0%,
		100% {
			scale: 1;
		}
		50% {
			scale: 1.025;
		}
	}

	@keyframes iconFloat {
		0%,
		100% {
			translate: 0 0;
		}
		50% {
			translate: 0 -4px;
		}
	}

	.spark {
		position: absolute;
		width: 11px;
		height: 11px;
		pointer-events: none;
		clip-path: polygon(50% 0, 60% 40%, 100% 50%, 60% 60%, 50% 100%, 40% 60%, 0 50%, 40% 40%);
		background: var(--gold);
		opacity: 0.9;
	}

	.spark.s1 {
		top: 16px;
		left: 18%;
	}

	.spark.s2 {
		top: 44px;
		right: 12%;
		width: 8px;
		height: 8px;
		background: var(--cyan);
	}

	.spark.s3 {
		bottom: 24px;
		left: 22%;
		width: 7px;
		height: 7px;
		background: var(--accent-2);
	}

	.spark.s4 {
		bottom: 54px;
		right: 19%;
		width: 9px;
		height: 9px;
		background: var(--text-3);
		opacity: 0.55;
	}

	.hero.scanning .spark {
		animation: softPulse 1.15s ease-in-out infinite;
	}

	@keyframes softPulse {
		0%,
		100% {
			opacity: 0.45;
		}
		50% {
			opacity: 1;
		}
	}

	.scan-progress :global(.job) {
		margin-bottom: 0;
		background: var(--card-sheen), var(--surface-1);
		border: 1px solid var(--card-border);
		border-radius: var(--radius-lg);
		box-shadow: var(--card-shadow);
		backdrop-filter: blur(var(--glass-blur));
		-webkit-backdrop-filter: blur(var(--glass-blur));
	}

	.stats {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 12px;
	}

	.lower {
		display: grid;
		grid-template-columns: minmax(0, 1.42fr) minmax(260px, 0.88fr);
		gap: 14px;
		align-items: stretch;
	}

	.panel {
		border-radius: var(--radius-2xl);
		padding: 19px 20px;
		background: var(--card-sheen), var(--surface-1);
		backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		-webkit-backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		border: 1px solid var(--card-border);
		box-shadow: var(--card-shadow);
		min-width: 0;
		position: relative;
	}

	.panel-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
		margin-bottom: 12px;
	}

	.panel-head h3 {
		margin: 0;
		font-size: 14px;
		font-weight: 660;
		letter-spacing: -0.015em;
	}

	.panel-head p {
		margin: 3px 0 0;
		color: var(--text-3);
		font-size: 10px;
		line-height: 1.4;
	}

	.local-chip {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 24px;
		padding: 0 8px;
		border-radius: 8px;
		background: var(--surface-hover);
		border: 1px solid var(--card-border);
		color: var(--text-3);
		font-size: 9px;
		white-space: nowrap;
		flex-shrink: 0;
	}

	.ghost-list,
	.cat-list {
		display: flex;
		flex-direction: column;
		gap: 7px;
	}

	.ghost-row,
	.cat-row {
		display: flex;
		align-items: center;
		gap: 10px;
		width: 100%;
		padding: 10px 11px;
		border-radius: 16px;
		border: 1px solid var(--card-border);
		background: var(--surface-hover);
		text-align: left;
	}

	.cat-row {
		cursor: pointer;
		transition:
			background-color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			scale 0.16s var(--ease-out);
	}

	.cat-row:hover {
		background: var(--surface-active);
		border-color: var(--hairline-strong);
	}

	.cat-row:active {
		scale: 0.986;
	}

	.row-icon {
		width: 34px;
		height: 34px;
		border-radius: 11px;
		flex: none;
		display: grid;
		place-items: center;
		background: var(--accent-soft);
		color: var(--accent);
	}

	.row-copy {
		display: flex;
		flex-direction: column;
		gap: 2px;
		flex: 1;
		min-width: 0;
	}

	.row-copy strong {
		font-size: 11.5px;
		font-weight: 600;
	}

	.row-copy small {
		color: var(--text-3);
		font-size: 9.5px;
		line-height: 1.3;
	}

	.ghost-size {
		font-size: 9px;
		color: var(--text-3);
		white-space: nowrap;
	}

	.cat-size {
		font-size: 11.5px;
		font-weight: 650;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	.row-arrow {
		display: grid;
		place-items: center;
		color: var(--text-3);
		flex: none;
	}

	.ghost-note {
		margin: 10px 0 0;
		display: flex;
		align-items: center;
		gap: 6px;
		color: var(--text-3);
		font-size: 9.5px;
	}

	.results-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: 8px;
		margin-bottom: 8px;
		color: var(--text-3);
		font-size: 9.5px;
	}

	.result-chip {
		display: inline-flex;
		align-items: center;
		padding: 4px 8px;
		border-radius: 7px;
		background: var(--warning-soft);
		color: var(--warning);
		font-size: 9px;
		font-weight: 620;
	}

	.results-foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		margin-top: 11px;
		padding-top: 11px;
		border-top: 1px solid var(--hairline);
	}

	.total-line {
		display: flex;
		flex-direction: column;
		gap: 1px;
	}

	.total-line .muted {
		color: var(--text-3);
		font-size: 9px;
	}

	.total-value {
		font-size: 19px;
		letter-spacing: -0.025em;
		font-weight: 675;
		font-variant-numeric: tabular-nums;
	}

	.results-foot :global(.btn) {
		min-width: 150px;
	}

	.prefs {
		display: flex;
		flex-direction: column;
	}

	.pref-list {
		display: flex;
		flex-direction: column;
		margin-top: 1px;
	}

	.pref-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 10px 0;
		border-top: 1px solid var(--hairline);
	}

	.pref-row:first-child {
		border-top: 0;
		padding-top: 2px;
	}

	.pref-copy {
		min-width: 0;
	}

	.pref-copy strong {
		display: block;
		font-size: 11px;
		font-weight: 600;
	}

	.pref-copy span {
		display: block;
		margin-top: 2px;
		color: var(--text-3);
		font-size: 9px;
		line-height: 1.35;
	}

	.pref-foot {
		margin-top: auto;
		padding-top: 10px;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		color: var(--text-3);
		font-size: 9px;
	}

	.pref-foot > span {
		display: inline-flex;
		align-items: center;
		gap: 5px;
	}

	.pref-link {
		display: inline-flex;
		align-items: center;
		gap: 3px;
		color: var(--accent-strong);
		font-size: 9.5px;
		font-weight: 620;
		white-space: nowrap;
	}

	.pref-link:hover {
		text-decoration: underline;
	}

	@media (max-width: 1120px) {
		.lower {
			grid-template-columns: 1fr;
		}
	}

	@media (max-width: 920px) {
		.hero {
			grid-template-columns: 1fr;
			padding: 22px;
		}

		.orb-wrap {
			min-height: 170px;
			order: -1;
		}

		.scan-orb {
			width: 158px;
			height: 158px;
		}

		.orb-core img {
			width: 68px;
			height: 68px;
		}

		.stats {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	@media (max-width: 640px) {
		.stats {
			grid-template-columns: 1fr;
		}

		.results-foot {
			flex-direction: column;
			align-items: stretch;
		}

		.results-foot :global(.btn) {
			width: 100%;
		}

		.row-copy small {
			display: none;
		}
	}
</style>
