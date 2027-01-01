<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Card from '../ui/Card.svelte';
	import StatTile from '../ui/StatTile.svelte';
	import Icon from '../ui/Icon.svelte';
	import Badge from '../ui/Badge.svelte';
	import Button from '../ui/Button.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import SearchInput from '../ui/SearchInput.svelte';
	import Sparkline from '../ui/Sparkline.svelte';
	import AppIcon from '../ui/AppIcon.svelte';
	import { getSystemStats, getTopProcesses, killProcess } from '../api';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes, formatPercent, formatRate, formatUptime } from '../format';
	import type { ProcessInfo, SystemStats } from '../types';

	let stats = $state<SystemStats | null>(null);
	let processes = $state<ProcessInfo[]>([]);
	let processSearch = $state('');
	let sortBy = $state<'cpu' | 'memory'>('cpu');
	let sortDir = $state<'desc' | 'asc'>('desc');
	let killTarget = $state<ProcessInfo | null>(null);
	let killing = $state(false);
	let recoveryTarget = $state<ProcessInfo | null>(null);
	let cpuHistory = $state<number[]>([]);
	let memHistory = $state<number[]>([]);

	let systemDisk = $derived(
		stats?.disks.find((d) => d.mountPoint.toLowerCase().startsWith('c:')) ?? stats?.disks[0] ?? null,
	);
	let filteredProcesses = $derived.by(() => {
		const q = processSearch.trim().toLowerCase();
		const list = q
			? processes.filter(
					(p) =>
						p.name.toLowerCase().includes(q) ||
						p.appName.toLowerCase().includes(q) ||
						p.exe.toLowerCase().includes(q) ||
						String(p.pid).includes(q),
				)
			: processes;
		const sorted = [...list].sort((a, b) => {
			const av = sortBy === 'cpu' ? a.cpu : a.memory;
			const bv = sortBy === 'cpu' ? b.cpu : b.memory;
			const diff = sortDir === 'desc' ? bv - av : av - bv;
			return diff !== 0 ? diff : b.cpu - a.cpu;
		});
		return sorted.slice(0, 30);
	});

	function setSort(key: 'cpu' | 'memory') {
		if (sortBy === key) {
			sortDir = sortDir === 'desc' ? 'asc' : 'desc';
		} else {
			sortBy = key;
			sortDir = 'desc';
		}
	}

	async function refreshProcesses() {
		try {
			const next = await getTopProcesses(150);
			processes = next;
		} catch {
			// ignore transient sampler errors
		}
	}

	function isServiceLike(proc: ProcessInfo): boolean {
		if (proc.isSystem32) return true;
		const name = proc.name.toLowerCase();
		const desc = proc.description.toLowerCase();
		return (
			proc.isImportant ||
			name.includes('service') ||
			name.endsWith('svc.exe') ||
			name.includes('daemon') ||
			desc.includes('service')
		);
	}

	function recoveryMessage(proc: ProcessInfo | null): string {
		if (!proc) return '';
		return `If ${proc.appName || proc.name} (PID ${proc.pid}) was needed, do not worry — most Windows services restart on reboot. To recover now:
1. Press Win+R, type services.msc and press Enter, find the service and click Start (set Startup type back to Automatic if it was changed).
2. If Windows Explorer/desktop/taskbar disappeared, press Ctrl+Shift+Esc → File → Run new task → type explorer.exe → Enter.
3. If audio, network or other Windows features still fail, sign out or restart Windows — stopped services start again automatically.`;
	}

	async function confirmKill() {
		const proc = killTarget;
		killTarget = null;
		if (!proc || killing) return;
		if (proc.isSystem32) {
			toasts.warning('Protected process', 'Windows System32 processes cannot be stopped from Revive PC Cleaner.');
			return;
		}
		killing = true;
		try {
			await killProcess(proc.pid, proc.name);
			toasts.success(`Stopped ${proc.name}`, `PID ${proc.pid} was terminated.`);
			if (isServiceLike(proc)) recoveryTarget = proc;
			await refreshProcesses();
		} catch (e) {
			toasts.error('Could not stop process', String(e));
		} finally {
			killing = false;
		}
	}

	function formatDiskRate(bytesPerSec: number): string {
		if (!bytesPerSec || bytesPerSec < 1) return '0 MB/s';
		const mb = bytesPerSec / (1024 * 1024);
		if (mb >= 1) return `${mb.toFixed(1)} MB/s`;
		return `${Math.max(1, Math.round(bytesPerSec / 1024))} KB/s`;
	}

	function formatNetworkRate(bytesPerSec: number): string {
		const bits = (bytesPerSec || 0) * 8;
		if (bits >= 1_000_000) return `${(bits / 1_000_000).toFixed(1)} Mbps`;
		if (bits >= 1000) return `${Math.round(bits / 1000)} Kbps`;
		return '0 Mbps';
	}

	onMount(() => {
		let alive = true;
		const loadStats = async () => {
			try {
				const next = await getSystemStats();
				if (alive && next) {
					stats = next;
					cpuHistory = [...cpuHistory, next.cpu.usage].slice(-60);
					memHistory = [...memHistory, next.memory.percent].slice(-60);
				}
			} catch {
				// sampler warming up
			}
		};
		const loadProcesses = async () => {
			try {
				const next = await getTopProcesses(150);
				if (alive) processes = next;
			} catch {
				// ignore
			}
		};
		loadStats();
		const t1 = setInterval(loadStats, 900);
		const t2 = setInterval(loadProcesses, 2000);
		loadProcesses();
		return () => {
			alive = false;
			clearInterval(t1);
			clearInterval(t2);
		};
	});
</script>

<PageHeader
	title="Performance"
	subtitle="Live CPU, memory, disk, GPU and network activity, sampled in the background without slowing the app."
/>

{#if !stats}
	<Card>
		<div class="loading">
			<span class="spinner"></span>
			<span>Starting the system monitor…</span>
		</div>
	</Card>
{:else}
	<div class="tiles">
		<StatTile
			label="CPU usage"
			value={formatPercent(stats.cpu.usage)}
			sub={`${stats.cpu.cores} cores`}
			icon="cpu"
			tone={stats.cpu.usage > 90 ? 'danger' : stats.cpu.usage > 70 ? 'warning' : 'default'}
		/>
		<StatTile
			label="Memory"
			value={formatPercent(stats.memory.percent)}
			sub={`${formatBytes(stats.memory.available)} free of ${formatBytes(stats.memory.total)}`}
			icon="memory"
			tone={stats.memory.percent > 90 ? 'danger' : stats.memory.percent > 75 ? 'warning' : 'default'}
		/>
		<StatTile
			label="System disk"
			value={systemDisk ? formatPercent(systemDisk.percent) : '—'}
			sub={systemDisk ? `${formatBytes(systemDisk.free)} free` : 'No disk data'}
			icon="disk"
			tone={systemDisk && systemDisk.percent > 90 ? 'danger' : systemDisk && systemDisk.percent > 80 ? 'warning' : 'default'}
		/>
		<StatTile
			label="Uptime"
			value={formatUptime(stats.uptimeSecs)}
			sub={`${stats.processCount} processes`}
			icon="clock"
		/>
	</div>

	<div class="grid">
		<Card>
			<div class="card-head">
				<div>
					<h2>CPU</h2>
					<p class="sub">{stats.cpu.brand || 'Processor'}{#if stats.cpu.frequencyMhz > 0} · {stats.cpu.frequencyMhz} MHz{/if}</p>
				</div>
				<span class="big tabular">{formatPercent(stats.cpu.usage)}</span>
			</div>
			<Sparkline data={cpuHistory} />
			<div class="cores">
				{#each stats.cpu.perCore as core, i}
					<div class="core-row">
						<span class="core-label">Core {i}</span>
						<span class="core-bar"><span style={`transform:scaleX(${Math.min(1, core / 100)})`}></span></span>
						<span class="core-value tabular">{formatPercent(core)}</span>
					</div>
				{/each}
			</div>
		</Card>

		<Card>
			<div class="card-head">
				<div>
					<h2>Memory</h2>
					<p class="sub">Physical RAM and page file</p>
				</div>
				<span class="big tabular">{formatPercent(stats.memory.percent)}</span>
			</div>
			<div class="usage-bar"><span style={`transform:scaleX(${Math.min(1, stats.memory.percent / 100)})`}></span></div>
			<Sparkline data={memHistory} color="var(--success)" />
			<div class="metrics">
				<div class="metric"><span>Used</span><strong class="tabular">{formatBytes(stats.memory.used)}</strong></div>
				<div class="metric"><span>Available</span><strong class="tabular">{formatBytes(stats.memory.available)}</strong></div>
				<div class="metric"><span>Total</span><strong class="tabular">{formatBytes(stats.memory.total)}</strong></div>
				<div class="metric"><span>Swap</span><strong class="tabular">{formatBytes(stats.memory.swapUsed)} / {formatBytes(stats.memory.swapTotal)}</strong></div>
			</div>
		</Card>

		<Card>
			<div class="card-head">
				<h2>Disks</h2>
			</div>
			<div class="list">
				{#each stats.disks as disk}
					<div class="disk-item">
						<div class="disk-top">
							<span class="disk-name"><Icon name="disk" size={15} /> {disk.name || disk.mountPoint} <span class="muted mono">{disk.mountPoint} · {disk.fileSystem}</span></span>
							<span class="tabular">{formatBytes(disk.free)} free</span>
						</div>
						<div class="usage-bar"><span class={disk.percent > 80 ? 'warn' : ''} style={`transform:scaleX(${Math.min(1, disk.percent / 100)})`}></span></div>
					</div>
				{:else}
					<div class="muted">No disks detected</div>
				{/each}
			</div>
		</Card>

		<Card>
			<div class="card-head">
				<div>
					<h2>GPU & Network</h2>
					<p class="sub">Adapters and live transfer rates</p>
				</div>
			</div>
			<div class="gpu-list">
				{#each stats.gpus as gpu}
					<div class="gpu-item">
						<span class="gpu-icon"><Icon name="gpu" size={16} /></span>
						<div class="gpu-text">
							<span class="gpu-name">{gpu.name}</span>
							<span class="muted">{gpu.vendor} · {formatBytes(gpu.vram)} VRAM</span>
						</div>
					</div>
				{:else}
					<div class="muted">No GPU adapter detected</div>
				{/each}
			</div>
			<div class="net-grid">
				<div class="net-tile">
					<span class="net-label"><Icon name="arrow-down" size={13} /> Download</span>
					<strong class="tabular">{formatRate(stats.network.receivedPerSec)}</strong>
				</div>
				<div class="net-tile">
					<span class="net-label"><Icon name="arrow-up" size={13} /> Upload</span>
					<strong class="tabular">{formatRate(stats.network.transmittedPerSec)}</strong>
				</div>
			</div>
		</Card>
	</div>

	<Card padding="none">
		<div class="process-head">
			<div>
				<h2>Top processes</h2>
				<p class="sub">{stats.hostname} · {stats.osName} {stats.osVersion} · {stats.isAdmin ? 'Administrator' : 'Standard user'}</p>
			</div>
			<SearchInput bind:value={processSearch} placeholder="Filter processes..." />
		</div>
		<div class="proc-table">
			<div class="proc-row header">
				<span>Process</span>
				<button type="button" class="sort-btn right" onclick={() => setSort('cpu')} title={`Sort by CPU (${sortBy === 'cpu' && sortDir === 'desc' ? 'ascending next' : 'descending next'})`}>
					CPU {#if sortBy === 'cpu'}<span class="sort-arrow">{sortDir === 'desc' ? '▼' : '▲'}</span>{/if}
				</button>
				<button type="button" class="sort-btn right" onclick={() => setSort('memory')} title={`Sort by memory (${sortBy === 'memory' && sortDir === 'desc' ? 'ascending next' : 'descending next'})`}>
					Memory {#if sortBy === 'memory'}<span class="sort-arrow">{sortDir === 'desc' ? '▼' : '▲'}</span>{/if}
				</button>
				<span class="right">Disk</span>
				<span class="right">Network</span>
				<span class="right">Action</span>
			</div>
			{#each filteredProcesses as proc (proc.pid)}
				<div class="proc-row">
					<div class="proc-identity">
						<AppIcon path={proc.exe} size={22} fallback="apps" />
						<div class="proc-main">
							<span class="proc-name">{proc.name}</span>
							<span class="proc-sub" title={proc.exe}>
								{proc.appName || proc.name} · PID {proc.pid}
								{#if proc.isImportant}
									<button type="button" class="proc-badge tip" data-tip={proc.description} aria-label={`Important process: ${proc.description}`}>
										<Badge variant="info">Important</Badge>
										<span class="tip-dot" aria-hidden="true">i</span>
									</button>
								{/if}
								{#if proc.isSystem32}
									<button type="button" class="proc-badge tip" data-tip={proc.description} aria-label={`System32 process: ${proc.description}`}>
										<Badge variant="caution">System32</Badge>
										<span class="tip-dot" aria-hidden="true">i</span>
									</button>
								{/if}
								{#if proc.isUnnecessary}
									<button type="button" class="proc-badge tip" data-tip={proc.description} aria-label={`Suggested unnecessary process: ${proc.description}`}>
										<Badge variant="neutral">Suggested unnecessary</Badge>
										<span class="tip-dot" aria-hidden="true">i</span>
									</button>
								{/if}
								{#if proc.exe && !proc.isImportant && !proc.isSystem32 && !proc.isUnnecessary}
									<span class="proc-path">{proc.exe}</span>
								{/if}
							</span>
						</div>
					</div>
					<span class={`right tabular${proc.cpu > 50 ? ' hot' : ''}`}>{formatPercent(proc.cpu)}</span>
					<span class="right tabular">{formatBytes(proc.memory)}</span>
					<span class="right tabular">{formatDiskRate(proc.diskBps)}</span>
					<span class="right tabular">{formatNetworkRate(proc.networkBps)}</span>
					<span class="right">
						<span class="tip-wrap" data-tip={proc.isSystem32 ? 'Windows System32 processes are protected and cannot be stopped from Revive PC Cleaner.' : 'Stop this process'}>
							<Button variant="ghost" size="sm" icon="cleanup" disabled={killing || proc.isSystem32} onclick={() => (killTarget = proc)}>Stop</Button>
						</span>
					</span>
				</div>
			{:else}
				<div class="proc-empty">No processes match your filter.</div>
			{/each}
		</div>
	</Card>

	<Dialog
		open={killTarget !== null}
		title={killTarget ? `${isServiceLike(killTarget) ? 'Stop service/important process' : 'Stop process'}: ${killTarget.name}?` : ''}
		message={killTarget
			? isServiceLike(killTarget)
				? `Caution: ${killTarget.appName || killTarget.name} (PID ${killTarget.pid}) looks like a Windows service or important system component. Stopping it can break Windows features, network/audio/security or open apps until it is restarted. Only continue if you are sure.${killTarget.description ? ` ${killTarget.description}` : ''}`
				: `${killTarget.appName || killTarget.name} (PID ${killTarget.pid}) will be terminated immediately. Unsaved work in this application may be lost.${killTarget.isUnnecessary ? ' It is an optional background app/updater suggested to close.' : ''}`
			: ''}
		confirmLabel={killTarget && isServiceLike(killTarget) ? 'Stop anyway' : 'Stop process'}
		danger
		onCancel={() => (killTarget = null)}
		onConfirm={confirmKill}
	/>

	<Dialog
		open={recoveryTarget !== null}
		title="Process stopped — how to recover if needed"
		message={recoveryMessage(recoveryTarget)}
		confirmLabel="Got it"
		onCancel={() => (recoveryTarget = null)}
		onConfirm={() => (recoveryTarget = null)}
	/>
{/if}

<style>
	.tiles {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--space-3);
		margin-bottom: var(--space-4);
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-4);
		margin-bottom: var(--space-4);
	}

	.grid :global(.card) {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.card-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
	}

	h2 {
		font-size: var(--text-lead);
		font-weight: 600;
	}

	.sub {
		margin-top: 2px;
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.big {
		font-size: var(--text-h2);
		font-weight: 600;
		letter-spacing: -0.02em;
	}

	.cores {
		display: flex;
		flex-direction: column;
		gap: 8px;
		max-height: 200px;
		overflow-y: auto;
		padding-right: 4px;
	}

	.core-row {
		display: grid;
		grid-template-columns: 62px minmax(0, 1fr) 50px;
		align-items: center;
		gap: 10px;
		font-size: var(--text-small);
	}

	.core-label {
		color: var(--text-3);
	}

	.core-bar,
	.usage-bar {
		height: 6px;
		background: var(--surface-3);
		border-radius: var(--radius-pill);
		overflow: hidden;
		display: block;
	}

	.core-bar span,
	.usage-bar span {
		display: block;
		height: 100%;
		width: 100%;
		background: var(--accent);
		border-radius: inherit;
		transform-origin: left center;
		transition: transform var(--dur-base) var(--ease-out);
	}

	.usage-bar span.warn {
		background: var(--warning);
	}

	.core-value {
		text-align: right;
		color: var(--text-2);
	}

	.metrics {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.metric {
		display: flex;
		justify-content: space-between;
		gap: 12px;
		padding: 7px 0;
		border-bottom: 1px solid var(--hairline);
		font-size: var(--text-body-sm);
	}

	.metric:last-child {
		border-bottom: none;
	}

	.metric span {
		color: var(--text-3);
	}

	.metric strong {
		font-weight: 500;
	}

	.list {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.disk-item {
		display: flex;
		flex-direction: column;
		gap: 7px;
	}

	.disk-top {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 12px;
		font-size: var(--text-body-sm);
	}

	.disk-name {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-weight: 500;
		min-width: 0;
	}

	.muted {
		color: var(--text-3);
		font-weight: 400;
	}

	.gpu-list {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.gpu-item {
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.gpu-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border-radius: 9px;
		background: var(--surface-2);
		color: var(--accent);
		flex-shrink: 0;
	}

	.gpu-text {
		display: flex;
		flex-direction: column;
		font-size: var(--text-small);
		min-width: 0;
	}

	.gpu-name {
		font-size: var(--text-body-sm);
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.net-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-3);
		margin-top: auto;
	}

	.net-tile {
		display: flex;
		flex-direction: column;
		gap: 3px;
		padding: 12px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
	}

	.net-label {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		font-size: var(--text-caption);
		color: var(--text-3);
		text-transform: uppercase;
		letter-spacing: 0.04em;
	}

	.net-tile strong {
		font-size: var(--text-lead);
		font-weight: 600;
	}

	.process-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		padding: 16px 18px;
		border-bottom: 1px solid var(--hairline);
		flex-wrap: wrap;
	}

	.proc-table {
		max-height: 420px;
		overflow-y: auto;
	}

	.proc-row {
		display: grid;
		grid-template-columns: minmax(0, 2.4fr) 70px 88px 82px 82px 64px;
		gap: 10px;
		align-items: center;
		padding: 8px 18px;
		border-bottom: 1px solid var(--hairline);
		font-size: var(--text-body-sm);
	}

	.proc-row:last-child {
		border-bottom: none;
	}

	.proc-row.header {
		position: sticky;
		top: 0;
		background: var(--surface-2);
		z-index: 1;
		font-size: var(--text-caption);
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-3);
		font-weight: 500;
	}

	.proc-row:not(.header):hover {
		background: var(--surface-hover);
	}

	.proc-name {
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.proc-main {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.proc-identity {
		display: flex;
		align-items: center;
		gap: 9px;
		min-width: 0;
	}

	.proc-sub {
		display: flex;
		align-items: center;
		gap: 5px;
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		min-width: 0;
	}

	.proc-path {
		overflow: hidden;
		text-overflow: ellipsis;
		opacity: 0.8;
	}

	.proc-badge {
		display: inline-flex;
		align-items: center;
		gap: 3px;
		position: relative;
		flex-shrink: 0;
		appearance: none;
		background: none;
		border: none;
		padding: 0;
		font: inherit;
		color: inherit;
		cursor: help;
	}

	.proc-badge:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
		border-radius: 6px;
	}

	.tip-dot {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 13px;
		height: 13px;
		border-radius: 50%;
		border: 1px solid var(--hairline-strong);
		font-size: 9px;
		font-weight: 700;
		color: var(--text-3);
		cursor: help;
		flex-shrink: 0;
	}

	.tip,
	.tip-wrap {
		position: relative;
	}

	.tip::after,
	.tip-wrap::after {
		content: attr(data-tip);
		position: absolute;
		bottom: calc(100% + 8px);
		left: 50%;
		transform: translateX(-50%) translateY(4px);
		width: max-content;
		max-width: 300px;
		padding: 7px 9px;
		border-radius: 8px;
		background: #0d1522;
		color: #eef4fb;
		font-size: 11px;
		font-weight: 500;
		line-height: 1.45;
		text-transform: none;
		letter-spacing: 0;
		white-space: normal;
		text-align: left;
		box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
		border: 1px solid var(--hairline-strong);
		opacity: 0;
		visibility: hidden;
		pointer-events: none;
		transition: opacity 0.14s ease, transform 0.14s ease;
		z-index: 20;
	}

	.tip:hover::after,
	.tip:focus-visible::after,
	.tip:focus-within::after,
	.tip-wrap:hover::after {		opacity: 1;
		visibility: visible;
		transform: translateX(-50%) translateY(0);
	}

	.sort-btn {
		appearance: none;
		background: none;
		border: none;
		padding: 0;
		color: inherit;
		font: inherit;
		letter-spacing: inherit;
		text-transform: inherit;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		gap: 4px;
		justify-content: flex-end;
	}

	.sort-btn:hover {
		color: var(--text);
	}

	.sort-arrow {
		font-size: 9px;
		color: var(--accent);
	}

	.proc-exe {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.right {
		text-align: right;
	}

	.hot {
		color: var(--danger);
	}

	.proc-empty {
		padding: 28px;
		text-align: center;
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.loading {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 48px;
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

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (max-width: 1080px) {
		.tiles {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.grid {
			grid-template-columns: 1fr;
		}
	}
</style>
