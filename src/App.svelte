<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';

	// Types
	interface SystemStats {
		cpu: CpuStats;
		memory: MemoryStats;
		disks: DiskStats[];
		gpus: GpuInfo[];
		network: NetworkStats;
		uptimeSecs: number;
		hostname: string;
		osName: string;
		osVersion: string;
		processCount: number;
		isAdmin: boolean;
	}

	interface CpuStats {
		brand: string;
		usage: number;
		perCore: number[];
		cores: number;
		frequencyMhz: number;
	}

	interface MemoryStats {
		total: number;
		used: number;
		available: number;
		percent: number;
		swapTotal: number;
		swapUsed: number;
	}

	interface DiskStats {
		name: string;
		mountPoint: string;
		fileSystem: string;
		total: number;
		used: number;
		free: number;
		percent: number;
		removable: boolean;
	}

	interface GpuInfo {
		name: string;
		vendor: string;
		vram: number;
	}

	interface NetworkStats {
		receivedPerSec: number;
		transmittedPerSec: number;
		totalReceived: number;
		totalTransmitted: number;
	}

	interface ProcessInfo {
		pid: number;
		name: string;
		cpu: number;
		memory: number;
		exe: string;
	}

	interface CleanupItem {
		id: string;
		path: string;
		label: string;
		bytes: number;
		isDir: boolean;
		category: string;
		risk: 'safe' | 'caution';
		requiresAdmin: boolean;
		kind: string;
	}

	interface CleanupCategory {
		id: string;
		name: string;
		description: string;
		icon: string;
		risk: 'safe' | 'caution';
		requiresAdmin: boolean;
		items: CleanupItem[];
		totalBytes: number;
	}

	interface CleanReport {
		freedBytes: number;
		deletedCount: number;
		failedCount: number;
		errors: string[];
		backupPath: string | null;
	}

	interface LeftoverItem {
		id: string;
		name: string;
		path: string;
		root: string;
		bytes: number;
		fileCount: number;
		reason: string;
	}

	interface RegistryIssue {
		id: string;
		hive: string;
		keyPath: string;
		valueName: string | null;
		label: string;
		detail: string;
		category: string;
		requiresAdmin: boolean;
	}

	interface InstalledApp {
		name: string;
		version: string;
		publisher: string;
		installLocation: string;
		uninstallString: string;
		sizeBytes: number;
	}

	interface PurgeBinEntry {
		id: string;
		originalName: string;
		path: string;
		bytes: number;
	}

	// State
	let activeTab = $state<'monitor' | 'junk' | 'leftovers' | 'registry' | 'purgebin'>('monitor');
	let isCleaning = $state(false);
	let isScanning = $state(false);
	let systemStats = $state<SystemStats | null>(null);
	let isAdmin = $state(false);
	let topProcesses = $state<Array<{ pid: number; name: string; cpu: number; memory: number; exe: string }>>([]);
	let monitorInterval: ReturnType<typeof setInterval> | null = null;

	// Junk Cleaner
	let junkCategories = $state<CleanupCategory[]>([]);
	let selectedJunkItems = $state<Set<string>>(new Set());
	let junkTotalSelected = $state(0);
	let junkTotalSelectedBytes = $state(0);

	// Leftovers
	let leftoverItems = $state<LeftoverItem[]>([]);
	let selectedLeftovers = $state<Set<string>>(new Set());
	let leftoverSearch = $state('');

	// Registry
	let registryIssues = $state<RegistryIssue[]>([]);
	let selectedRegistry = $state<Set<string>>(new Set());
	let registrySearch = $state('');
	let installedApps = $state<InstalledApp[]>([]);

	// Purge Bin
	let purgeBinItems = $state<PurgeBinEntry[]>([]);
	let selectedPurgeBin = $state<Set<string>>(new Set());

	// Derived
	let filteredLeftoversList = $derived(
		leftoverSearch.trim()
			? leftoverItems.filter(i =>
				i.name.toLowerCase().includes(leftoverSearch.toLowerCase()) ||
				i.path.toLowerCase().includes(leftoverSearch.toLowerCase()) ||
				i.root.toLowerCase().includes(leftoverSearch.toLowerCase())
			)
			: leftoverItems
	);
	let filteredRegistryList = $derived(
		registrySearch.trim()
			? registryIssues.filter(i =>
				i.label.toLowerCase().includes(registrySearch.toLowerCase()) ||
				i.detail.toLowerCase().includes(registrySearch.toLowerCase()) ||
				i.category.toLowerCase().includes(registrySearch.toLowerCase())
			)
			: registryIssues
	);

	// Helpers
	function formatBytes(bytes: number): string {
		if (bytes === 0) return '0 B';
		const units = ['B', 'KB', 'MB', 'GB', 'TB'];
		const i = Math.floor(Math.log(bytes) / Math.log(1024));
		return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
	}

	function formatUptime(secs: number): string {
		const days = Math.floor(secs / 86400);
		const hours = Math.floor((secs % 86400) / 3600);
		const mins = Math.floor((secs % 3600) / 60);
		if (days > 0) return `${days}d ${hours}h ${mins}m`;
		if (hours > 0) return `${hours}h ${mins}m`;
		return `${mins}m`;
	}

	function addToast(type: 'success' | 'error' | 'warning', message: string) {
		// Minimal toast implementation
	}

	function showConfirm(title: string, message: string): Promise<boolean> {
		return window.confirm(message);
	}

	// Monitor
	async function refreshMonitor() {
		try {
			const stats = await invoke<SystemStats>('get_system_stats');
			systemStats = stats;
			isAdmin = stats.isAdmin;
			const processes = await invoke<Array<{ pid: number; name: string; cpu: number; memory: number; exe: string }>>('get_top_processes', { limit: 15 });
			topProcesses = processes;
		} catch (e) {
			console.error('Monitor refresh failed:', e);
		}
	}

	function startMonitorAutoRefresh() {
		monitorInterval = setInterval(() => {
			if (activeTab === 'monitor') {
				refreshMonitor();
			}
		}, 2000);
	}

	function stopMonitorAutoRefresh() {
		if (monitorInterval) {
			clearInterval(monitorInterval);
			monitorInterval = null;
		}
	}

	// Junk Cleaner
	async function scanJunk() {
		isScanning = true;
		selectedJunkItems.clear();
		junkTotalSelected = 0;
		junkTotalSelectedBytes = 0;
		try {
			const cats = await invoke<CleanupCategory[]>('scan_cleanup');
			junkCategories = cats;
		} catch (e) {
			console.error('Scan failed:', e);
		} finally {
			isScanning = false;
		}
	}

	function toggleJunkItem(itemId: string, bytes: number) {
		if (selectedJunkItems.has(itemId)) {
			selectedJunkItems.delete(itemId);
			junkTotalSelected--;
			junkTotalSelectedBytes -= bytes;
		} else {
			selectedJunkItems.add(itemId);
			junkTotalSelected++;
			junkTotalSelectedBytes += bytes;
		}
	}

	function toggleJunkCategory(category: CleanupCategory) {
		const allSelected = category.items.every(i => selectedJunkItems.has(i.id));
		if (allSelected) {
			category.items.forEach(i => {
				selectedJunkItems.delete(i.id);
				junkTotalSelected--;
				junkTotalSelectedBytes -= i.bytes;
			});
		} else {
			category.items.forEach(i => {
				if (!selectedJunkItems.has(i.id)) {
					selectedJunkItems.add(i.id);
					junkTotalSelected++;
					junkTotalSelectedBytes += i.bytes;
				}
			});
		}
	}

	function isJunkCategorySelected(category: CleanupCategory): boolean {
		return category.items.every(i => selectedJunkItems.has(i.id));
	}

	function isJunkCategoryPartial(category: CleanupCategory): boolean {
		return category.items.some(i => selectedJunkItems.has(i.id)) && !isJunkCategorySelected(category);
	}

	async function cleanJunk() {
		if (selectedJunkItems.size === 0) return;
		const confirmed = await showConfirm(
			'Clean selected items?',
			`This will move ${junkTotalSelected} item(s) (${formatBytes(junkTotalSelectedBytes)}) to the Purge Bin. Items can be restored from there.`
		);
		if (!confirmed) return;

		isCleaning = true;
		const itemsToClean = junkCategories.flatMap(c => c.items).filter(i => selectedJunkItems.has(i.id));
		try {
			const report = await invoke<CleanReport>('clean_cleanup', { items: itemsToClean, isAdmin });
			console.log(`Freed ${report.freedBytes} bytes (${report.deletedCount} items)`);
			if (report.errors.length > 0) {
				console.warn(`${report.errors.length} item(s) failed`);
			}
			await scanJunk();
		} catch (e: any) {
			console.error('Clean failed:', e);
		} finally {
			isCleaning = false;
		}
	}

	// Leftovers
	async function scanLeftovers() {
		isScanning = true;
		selectedLeftovers.clear();
		try {
			const items = await invoke<LeftoverItem[]>('scan_leftovers');
			leftoverItems = items;
		} catch (e) {
			console.error('Scan failed:', e);
		} finally {
			isScanning = false;
		}
	}

	function toggleLeftover(itemId: string) {
		if (selectedLeftovers.has(itemId)) {
			selectedLeftovers.delete(itemId);
		} else {
			selectedLeftovers.add(itemId);
		}
	}

	async function cleanLeftovers() {
		if (selectedLeftovers.size === 0) return;
		const confirmed = await showConfirm(
			'Delete selected leftover folders?',
			`This will move ${selectedLeftovers.size} folder(s) to the Purge Bin. Items can be restored from there.`
		);
		if (!confirmed) return;

		isCleaning = true;
		const itemsToClean = leftoverItems.filter(i => selectedLeftovers.has(i.id));
		try {
			const report = await invoke<CleanReport>('clean_leftovers', { items: itemsToClean });
			console.log(`Freed ${report.freedBytes} bytes (${report.deletedCount} folders)`);
			await scanLeftovers();
		} catch (e: any) {
			console.error('Clean failed:', e);
		} finally {
			isCleaning = false;
		}
	}

	// Registry
	async function scanRegistry() {
		isScanning = true;
		selectedRegistry.clear();
		try {
			const [issues, apps] = await Promise.all([
				invoke<RegistryIssue[]>('scan_registry'),
				invoke<InstalledApp[]>('list_installed_apps')
			]);
			registryIssues = issues;
			installedApps = apps;
		} catch (e) {
			console.error('Scan failed:', e);
		} finally {
			isScanning = false;
		}
	}

	function toggleRegistry(issueId: string) {
		if (selectedRegistry.has(issueId)) {
			selectedRegistry.delete(issueId);
		} else {
			selectedRegistry.add(issueId);
		}
	}

	async function cleanRegistry() {
		if (selectedRegistry.size === 0) return;
		const confirmed = await showConfirm(
			'Fix selected registry issues?',
			`This will delete ${selectedRegistry.size} registry key(s)/value(s). A backup will be created first.`
		);
		if (!confirmed) return;

		isCleaning = true;
		const itemsToClean = registryIssues.filter(i => selectedRegistry.has(i.id));
		try {
			const report = await invoke<CleanReport>('clean_registry', { items: itemsToClean, isAdmin });
			console.log(`Fixed ${report.deletedCount} issue(s)`);
			if (report.errors.length > 0) {
				console.warn(`${report.errors.length} issue(s) failed`);
			}
			await scanRegistry();
		} catch (e: any) {
			console.error('Clean failed:', e);
		} finally {
			isCleaning = false;
		}
	}

	// Purge Bin
	async function loadPurgeBin() {
		try {
			purgeBinItems = await invoke<PurgeBinEntry[]>('list_purge_bin');
			selectedPurgeBin.clear();
		} catch (e) {
			console.error('Load purge bin failed:', e);
		}
	}

	function togglePurgeBin(itemId: string) {
		if (selectedPurgeBin.has(itemId)) {
			selectedPurgeBin.delete(itemId);
		} else {
			selectedPurgeBin.add(itemId);
		}
	}

	async function restorePurgeBin() {
		if (selectedPurgeBin.size === 0) return;
		const confirmed = await showConfirm(
			'Restore selected items?',
			`This will restore ${selectedPurgeBin.size} item(s) from the Purge Bin.`
		);
		if (!confirmed) return;

		for (const id of selectedPurgeBin) {
			try {
				await invoke('restore_purge_bin', { entryId: id });
			} catch (e: any) {
				console.error('Restore failed:', e);
			}
		}
		selectedPurgeBin.clear();
		await loadPurgeBin();
	}

	async function emptyPurgeBin() {
		if (purgeBinItems.length === 0) return;
		const confirmed = await showConfirm(
			'Empty Purge Bin?',
			`This will permanently delete ${purgeBinItems.length} item(s). This action cannot be undone.`
		);
		if (!confirmed) return;

		try {
			const report = await invoke<CleanReport>('empty_purge_bin');
			console.log(`Permanently deleted ${report.deletedCount} item(s)`);
			await loadPurgeBin();
		} catch (e: any) {
			console.error('Empty purge bin failed:', e);
		}
	}

	// Init
	onMount(() => {
		refreshMonitor();
		startMonitorAutoRefresh();
		loadPurgeBin();

		return () => {
			stopMonitorAutoRefresh();
		};
	});

	function setTab(tab: 'monitor' | 'junk' | 'leftovers' | 'registry' | 'purgebin') {
		activeTab = tab;
		if (tab === 'junk' && junkCategories.length === 0 && !isScanning) scanJunk();
		if (tab === 'leftovers' && leftoverItems.length === 0 && !isScanning) scanLeftovers();
		if (tab === 'registry' && registryIssues.length === 0 && !isScanning) scanRegistry();
		if (tab === 'purgebin') loadPurgeBin();
	}
</script>

<div class="app">
	<aside class="sidebar">
		<div class="sidebar-header">
			<div class="sidebar-title">
				<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 10c0 6-8 6-8 6"/><path d="M10 4v10"/><path d="M10 4a2 2 0 0 1 2 2"/><path d="M2 14h20"/></svg>
				PC Cleaner
			</div>
		</div>
		<ul class="nav-list">
			<li class="nav-item" class:active={activeTab === 'monitor'}>
				<button class="nav-btn" onclick={() => setTab('monitor')}>
					<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="20" x2="18" y2="10"/><line x1="12" y1="20" x2="12" y2="4"/><line x1="6" y1="20" x2="6" y2="14"/></svg>
					System Monitor
				</button>
			</li>
			<li class="nav-item" class:active={activeTab === 'junk'}>
				<button class="nav-btn" onclick={() => setTab('junk')}>
					<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
					Junk Cleaner
					{#if junkTotalSelected > 0}
						<span class="nav-badge">{junkTotalSelected}</span>
					{/if}
				</button>
			</li>
			<li class="nav-item" class:active={activeTab === 'leftovers'}>
				<button class="nav-btn" onclick={() => setTab('leftovers')}>
					<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
					Leftover Finder
					{#if selectedLeftovers.size > 0}
						<span class="nav-badge">{selectedLeftovers.size}</span>
					{/if}
				</button>
			</li>
			<li class="nav-item" class:active={activeTab === 'registry'}>
				<button class="nav-btn" onclick={() => setTab('registry')}>
					<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 9h6"/><path d="M9 15h6"/></svg>
					Registry Cleaner
					{#if selectedRegistry.size > 0}
						<span class="nav-badge">{selectedRegistry.size}</span>
					{/if}
				</button>
			</li>
			<li class="nav-item" class:active={activeTab === 'purgebin'}>
				<button class="nav-btn" onclick={() => setTab('purgebin')}>
					<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
					Purge Bin
					{#if purgeBinItems.length > 0}
						<span class="nav-badge">{purgeBinItems.length}</span>
					{/if}
				</button>
			</li>
		</ul>
		<div class="sidebar-footer">
			Version 0.2.0 • Tauri + Svelte 5
		</div>
	</aside>

	<main class="main-content">
		{#if activeTab === 'monitor'}
			<div class="tab-panel">
				<div class="panel-header">
					<h1 class="panel-title">System Monitor</h1>
					<div class="panel-actions">
						<button class="btn btn-secondary" onclick={refreshMonitor} disabled={isScanning}>
							<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
							Refresh
						</button>
					</div>
				</div>

				{#if systemStats}
					<div class="stats-grid">
						<div class="stat-card">
							<div class="stat-label">CPU Usage</div>
							<div class="stat-value" class:warning={systemStats.cpu.usage > 70} class:danger={systemStats.cpu.usage > 90}>
								{systemStats.cpu.usage.toFixed(1)}%
							</div>
						</div>
						<div class="stat-card">
							<div class="stat-label">Memory Usage</div>
							<div class="stat-value" class:warning={systemStats.memory.percent > 70} class:danger={systemStats.memory.percent > 90}>
								{systemStats.memory.percent.toFixed(1)}%
							</div>
						</div>
						<div class="stat-card">
							<div class="stat-label">Available Memory</div>
							<div class="stat-value">{formatBytes(systemStats.memory.available)}</div>
						</div>
						<div class="stat-card">
							<div class="stat-label">Uptime</div>
							<div class="stat-value">{formatUptime(systemStats.uptimeSecs)}</div>
						</div>
					</div>

					<div class="monitor-grid">
						<div class="monitor-card">
							<div class="monitor-card-header">
								<span class="monitor-card-title">CPU: {systemStats.cpu.brand || 'Unknown'}</span>
								<span>{systemStats.cpu.cores} cores @ {systemStats.cpu.frequencyMhz} MHz</span>
							</div>
							<div class="monitor-card-body">
								<div class="metric-row">
									<span class="metric-label">Total Usage</span>
									<span class="metric-value">{systemStats.cpu.usage.toFixed(1)}%</span>
								</div>
								{#each systemStats.cpu.perCore as core, i}
									<div class="metric-row">
										<span class="metric-label">Core {i}</span>
										<span class="metric-value">{core.toFixed(1)}%</span>
									</div>
								{/each}
							</div>
						</div>

						<div class="monitor-card">
							<div class="monitor-card-header">
								<span class="monitor-card-title">Memory</span>
							</div>
							<div class="monitor-card-body">
								<div class="metric-row">
									<span class="metric-label">Total</span>
									<span class="metric-value">{formatBytes(systemStats.memory.total)}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Used</span>
									<span class="metric-value">{formatBytes(systemStats.memory.used)}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Available</span>
									<span class="metric-value">{formatBytes(systemStats.memory.available)}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Swap Used / Total</span>
									<span class="metric-value">{formatBytes(systemStats.memory.swapUsed)} / {formatBytes(systemStats.memory.swapTotal)}</span>
								</div>
							</div>
						</div>

						<div class="monitor-card">
							<div class="monitor-card-header">
								<span class="monitor-card-title">Disks</span>
							</div>
							<div class="monitor-card-body">
								{#each systemStats.disks as disk}
									<div class="metric-row">
										<span class="metric-label">{disk.name} ({disk.mountPoint})</span>
										<span class="metric-value" class:warning={disk.percent > 70} class:danger={disk.percent > 90}>
											{disk.percent.toFixed(1)}% ({formatBytes(disk.free)} free)
										</span>
									</div>
								{/each}
							</div>
						</div>

						<div class="monitor-card">
							<div class="monitor-card-header">
								<span class="monitor-card-title">GPUs</span>
							</div>
							<div class="monitor-card-body">
								{#if systemStats.gpus.length === 0}
									<div class="empty-state">No GPUs detected</div>
								{:else}
									{#each systemStats.gpus as gpu}
										<div class="metric-row">
											<span class="metric-label">{gpu.name} ({gpu.vendor})</span>
											<span class="metric-value">VRAM: {formatBytes(gpu.vram)}</span>
										</div>
									{/each}
								{/if}
							</div>
						</div>

						<div class="monitor-card">
							<div class="monitor-card-header">
								<span class="monitor-card-title">Network</span>
							</div>
							<div class="monitor-card-body">
								<div class="metric-row">
									<span class="metric-label">Download</span>
									<span class="metric-value">{formatBytes(systemStats.network.receivedPerSec)}/s</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Upload</span>
									<span class="metric-value">{formatBytes(systemStats.network.transmittedPerSec)}/s</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Total Received</span>
									<span class="metric-value">{formatBytes(systemStats.network.totalReceived)}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Total Sent</span>
									<span class="metric-value">{formatBytes(systemStats.network.totalTransmitted)}</span>
								</div>
							</div>
						</div>

						<div class="monitor-card">
							<div class="monitor-card-header">
								<span class="monitor-card-title">System Info</span>
							</div>
							<div class="monitor-card-body">
								<div class="metric-row">
									<span class="metric-label">Hostname</span>
									<span class="metric-value">{systemStats.hostname}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">OS</span>
									<span class="metric-value">{systemStats.osName} {systemStats.osVersion}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Processes</span>
									<span class="metric-value">{systemStats.processCount}</span>
								</div>
								<div class="metric-row">
									<span class="metric-label">Admin Rights</span>
									<span class="metric-value">{systemStats.isAdmin ? 'Yes' : 'No'}</span>
								</div>
							</div>
						</div>
					</div>

					<div class="section">
						<h2 class="section-title">Top Processes (by CPU)</h2>
						<div class="card">
							<div class="process-list">
								<div class="process-row">
									<span>PID</span>
									<span class="process-name">Name</span>
									<span>CPU %</span>
									<span>Memory</span>
									<span class="process-exe">Path</span>
								</div>
								{#each topProcesses as proc}
									<div class="process-row">
										<span>{proc.pid}</span>
										<span class="process-name">{proc.name}</span>
										<span>{proc.cpu.toFixed(1)}%</span>
										<span>{formatBytes(proc.memory)}</span>
										<span class="process-exe">{proc.exe || 'N/A'}</span>
									</div>
								{/each}
							</div>
						</div>
					</div>
				{:else}
					<div class="loading">
						<div class="spinner"></div>
						Loading system stats...
					</div>
				{/if}
			</div>
		{:else if activeTab === 'junk'}
			<div class="tab-panel">
				<div class="panel-header">
					<h1 class="panel-title">Junk Cleaner</h1>
					<div class="panel-actions">
						<button class="btn btn-secondary" onclick={scanJunk} disabled={isScanning}>
							<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
							Scan
						</button>
						{#if junkTotalSelected > 0}
							<button class="btn btn-danger" onclick={cleanJunk} disabled={isCleaning}>
								<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
								Clean {junkTotalSelected} ({formatBytes(junkTotalSelectedBytes)})
							</button>
						{/if}
					</div>
				</div>

				{#if junkCategories.length === 0 && !isScanning}
					<div class="card">
						<div class="empty-state">
							<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
							<h3>No junk found</h3>
							<p>Click Scan to find temporary files, caches, and other junk</p>
						</div>
					</div>
				{:else}
					{#each junkCategories as category}
						<div class="card">
							<div class="card-header">
								<label class="category-select-all">
									<input
										type="checkbox"
										checked={isJunkCategorySelected(category)}
										indeterminate={isJunkCategoryPartial(category)}
										onchange={() => toggleJunkCategory(category)}
									/>
									<span>{category.name}</span>
									<span style="color: var(--fg-muted); font-weight: normal;">({formatBytes(category.totalBytes)})</span>
								</label>
								<span class="item-risk {category.risk}">{category.risk}</span>
								{#if category.requiresAdmin && !isAdmin}
									<span class="admin-badge caution">Admin Required</span>
								{:else if category.requiresAdmin}
									<span class="admin-badge safe">Admin</span>
								{/if}
							</div>
							<div class="card-body">
								{#each category.items as item}
									<div class="item-row">
										<input
											type="checkbox"
											class="item-checkbox"
											checked={selectedJunkItems.has(item.id)}
											onchange={() => toggleJunkItem(item.id, item.bytes)}
										/>
										<div class="item-info">
											<div class="item-name">{item.label}</div>
											<div class="item-path">{item.path}</div>
										</div>
										<span class="item-size">{formatBytes(item.bytes)}</span>
										<span class="item-risk {item.risk}">{item.risk}</span>
										{#if item.requiresAdmin && !isAdmin}
											<span class="admin-badge caution">Admin Required</span>
										{:else if item.requiresAdmin}
											<span class="admin-badge safe">Admin</span>
										{/if}
									</div>
								{/each}
							</div>
						</div>
					{/each}
				{/if}
			</div>
		{:else if activeTab === 'leftovers'}
			<div class="tab-panel">
				<div class="panel-header">
					<h1 class="panel-title">Leftover Finder</h1>
					<div class="panel-actions">
						<div class="search-box" style="flex: 1; max-width: 320px;">
							<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
							<input type="search" placeholder="Search leftovers..." bind:value={leftoverSearch} />
						</div>
						<button class="btn btn-secondary" onclick={scanLeftovers} disabled={isScanning}>
							<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
							Scan
						</button>
						{#if selectedLeftovers.size > 0}
							<button class="btn btn-danger" onclick={cleanLeftovers} disabled={isCleaning}>
								<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
								Delete {selectedLeftovers.size}
							</button>
						{/if}
					</div>
				</div>

				{#if leftoverItems.length === 0 && !isScanning}
					<div class="card">
						<div class="empty-state">
							<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
							<h3>No leftovers found</h3>
							<p>Click Scan to find folders from uninstalled applications</p>
						</div>
					</div>
				{:else}
					{@const allSelected = filteredLeftoversList.length > 0 && filteredLeftoversList.every(i => selectedLeftovers.has(i.id))}
					{@const partialSelected = filteredLeftoversList.some(i => selectedLeftovers.has(i.id)) && !allSelected}
					<div class="card">
						<div class="card-header">
							<label class="category-select-all" onclick={() => {
								if (allSelected) {
									filteredLeftoversList.forEach(i => selectedLeftovers.delete(i.id));
								} else {
									filteredLeftoversList.forEach(i => selectedLeftovers.add(i.id));
								}
							}}>
								<input
									type="checkbox"
									checked={allSelected}
									indeterminate={partialSelected}
								/>
								<span>Select all {filteredLeftoversList.length} item(s)</span>
							</label>
						</div>
						<div class="card-body" style="padding: 0;">
							{#each filteredLeftoversList as item}
								<div class="item-row">
									<input
										type="checkbox"
										class="item-checkbox"
										checked={selectedLeftovers.has(item.id)}
										onchange={() => toggleLeftover(item.id)}
									/>
									<div class="item-info" style="flex: 1;">
										<div class="item-name">{item.name}</div>
										<div class="item-path">{item.root} • {item.path}</div>
									</div>
									<span class="item-size">{formatBytes(item.bytes)}</span>
									<span class="item-size">{item.fileCount} files</span>
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		{:else if activeTab === 'registry'}
			<div class="tab-panel">
				<div class="panel-header">
					<h1 class="panel-title">Registry Cleaner</h1>
					<div class="panel-actions">
						<div class="search-box" style="flex: 1; max-width: 320px;">
							<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
							<input type="search" placeholder="Search issues..." bind:value={registrySearch} />
						</div>
						<button class="btn btn-secondary" onclick={scanRegistry} disabled={isScanning}>
							<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
							Scan
						</button>
						{#if selectedRegistry.size > 0}
							<button class="btn btn-danger" onclick={cleanRegistry} disabled={isCleaning}>
								<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 3a5 5 0 0 1 5 5v14a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a5 5 0 0 1 5-5h14z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>
								Fix {selectedRegistry.size}
							</button>
						{/if}
					</div>
				</div>

				{#if registryIssues.length === 0 && !isScanning}
					<div class="card">
						<div class="empty-state">
							<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 9h6"/><path d="M9 15h6"/></svg>
							<h3>No registry issues found</h3>
							<p>Click Scan to find orphaned uninstall entries, invalid startup items, and missing app paths</p>
						</div>
					</div>
				{:else}
					{@const allSelected = filteredRegistryList.length > 0 && filteredRegistryList.every(i => selectedRegistry.has(i.id))}
					{@const partialSelected = filteredRegistryList.some(i => selectedRegistry.has(i.id)) && !allSelected}
					<div class="card">
						<div class="card-header">
							<label class="category-select-all" onclick={() => {
								if (allSelected) {
									filteredRegistryList.forEach(i => selectedRegistry.delete(i.id));
								} else {
									filteredRegistryList.forEach(i => selectedRegistry.add(i.id));
								}
							}}>
								<input
									type="checkbox"
									checked={allSelected}
									indeterminate={partialSelected}
								/>
								<span>Select all {filteredRegistryList.length} issue(s)</span>
							</label>
						</div>
						<div class="card-body" style="padding: 0;">
							{#each filteredRegistryList as issue}
								<div class="item-row">
									<input
										type="checkbox"
										class="item-checkbox"
										checked={selectedRegistry.has(issue.id)}
										onchange={() => toggleRegistry(issue.id)}
									/>
									<div class="item-info" style="flex: 1;">
										<div class="item-name">{issue.label}</div>
										<div class="item-path">{issue.category} • {issue.detail}</div>
									</div>
									<span class="item-risk {issue.requiresAdmin ? 'caution' : 'safe'}">
										{issue.requiresAdmin ? 'Admin' : 'User'}
									</span>
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		{:else if activeTab === 'purgebin'}
			<div class="tab-panel">
				<div class="panel-header">
					<h1 class="panel-title">Purge Bin</h1>
					<div class="panel-actions">
						<button class="btn btn-secondary" onclick={loadPurgeBin} disabled={isCleaning}>
							<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
							Refresh
						</button>
						{#if selectedPurgeBin.size > 0}
							<button class="btn btn-primary" onclick={restorePurgeBin} disabled={isCleaning}>
								<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M23 4v6h-6"/><path d="M1 20v-6h6"/><path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/></svg>
								Restore {selectedPurgeBin.size}
							</button>
						{/if}
						<button class="btn btn-danger" onclick={emptyPurgeBin} disabled={isCleaning || purgeBinItems.length === 0}>
							<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
							Empty All
						</button>
					</div>
				</div>

				{#if purgeBinItems.length === 0}
					<div class="card">
						<div class="empty-state">
							<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/></svg>
							<h3>Purge Bin is empty</h3>
							<p>Cleaned items are moved here temporarily and can be restored before emptying.</p>
						</div>
					</div>
				{:else}
					<div class="card">
						<div class="card-body" style="padding: 0;">
							{#each purgeBinItems as item}
								<div class="item-row">
									<input
										type="checkbox"
										class="item-checkbox"
										checked={selectedPurgeBin.has(item.id)}
										onchange={() => togglePurgeBin(item.id)}
									/>
									<div class="item-info" style="flex: 1;">
										<div class="item-name">{item.originalName}</div>
										<div class="item-path">{item.path}</div>
									</div>
									<span class="item-size">{formatBytes(item.bytes)}</span>
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		{/if}
	</main>
</div>
