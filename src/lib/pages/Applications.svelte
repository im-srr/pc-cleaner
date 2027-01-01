<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Checkbox from '../ui/Checkbox.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import SearchInput from '../ui/SearchInput.svelte';
	import SegmentedControl from '../ui/SegmentedControl.svelte';
	import JobProgress from '../ui/JobProgress.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import AppIcon from '../ui/AppIcon.svelte';
	import { cleanLeftovers, listBloatware, listInstalledApps, listStoreApps, newJobId, removeBloatware, removeStoreApp, scanLeftovers, uninstallApp } from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes } from '../format';
	import type { BloatwareEntry, InstalledApp, LeftoverItem, PageId, StoreApp } from '../types';

	let { navigate }: { navigate: (page: PageId) => void } = $props();

	let tab = $state<'apps' | 'leftovers' | 'store'>('apps');
	let apps = $state<InstalledApp[]>([]);
	let appsLoading = $state(false);
	let appSearch = $state('');

	let leftovers = $state<LeftoverItem[]>([]);
	let scannedLeftovers = $state(false);
	let scanning = $state(false);
	let jobId = $state<string | null>(null);
	let selected = $state<Set<string>>(new Set());
	let confirmOpen = $state(false);
	let cleaning = $state(false);
	let pending = $state<LeftoverItem[]>([]);
	let uninstallTarget = $state<InstalledApp | null>(null);
	let uninstalling = $state(false);
	let uninstallNote = $state('');
	let storeApps = $state<StoreApp[]>([]);
	let bloatware = $state<BloatwareEntry[]>([]);
	let storeLoading = $state(false);
	let bloatTarget = $state<BloatwareEntry | null>(null);
	let removingBloat = $state(false);
	let storeTarget = $state<StoreApp | null>(null);
	let removingStore = $state(false);
	let installedBloat = $derived(bloatware.filter((b) => b.installed));

	let filteredApps = $derived(
		appSearch.trim()
			? apps.filter((a) => {
					const q = appSearch.toLowerCase();
					return (
						a.name.toLowerCase().includes(q) ||
						a.publisher.toLowerCase().includes(q) ||
						a.installLocation.toLowerCase().includes(q)
					);
				})
			: apps,
	);
	let selectedItems = $derived(leftovers.filter((i) => selected.has(i.id)));
	let selectedBytes = $derived(selectedItems.reduce((sum, i) => sum + i.bytes, 0));
	let leftoversTotalBytes = $derived(leftovers.reduce((sum, i) => sum + i.bytes, 0));

	onMount(() => {
		loadApps();
	});

	async function loadApps() {
		appsLoading = true;
		try {
			apps = await listInstalledApps();
		} catch (e) {
			toasts.error('Could not load installed applications', String(e));
		} finally {
			appsLoading = false;
		}
	}

	async function loadStore() {
		storeLoading = true;
		try {
			const [store, bloat] = await Promise.all([listStoreApps(), listBloatware()]);
			storeApps = store;
			bloatware = bloat;
		} catch (e) {
			toasts.error('Could not read Windows Store packages', String(e));
		} finally {
			storeLoading = false;
		}
	}

	function switchTab(next: 'apps' | 'leftovers' | 'store') {
		tab = next;
		if (next === 'store' && storeApps.length === 0 && !storeLoading) loadStore();
	}

	async function confirmRemoveStore() {
		const item = storeTarget;
		storeTarget = null;
		if (!item || removingStore) return;
		removingStore = true;
		try {
			const removed = await removeStoreApp(item.fullName);
			toasts.success(
				`Removed ${removed}`,
				'Removed this Store app for your user. You can reinstall it from Microsoft Store if needed.',
			);
			await loadStore();
		} catch (e) {
			toasts.error('Could not remove Store app', String(e));
		} finally {
			removingStore = false;
		}
	}

	async function confirmRemoveBloat() {
		const item = bloatTarget;
		bloatTarget = null;
		if (!item || removingBloat) return;
		removingBloat = true;
		try {
			const removed = await removeBloatware(item.packageName);
			toasts.success(
				`Removed ${removed}`,
				'Removed for this user. You can reinstall it from Microsoft Store if needed.',
			);
			await loadStore();
		} catch (e) {
			toasts.error('Could not remove app', String(e));
		} finally {
			removingBloat = false;
		}
	}

	async function startLeftoverScan() {
		if (scanning) return;
		scanning = true;
		scannedLeftovers = false;
		selected = new Set();
		jobId = newJobId();
		jobs.start(jobId, 'Scanning leftover folders');
		try {
			const result = await scanLeftovers(jobId);
			leftovers = result.data;
			scannedLeftovers = true;
			if (result.cancelled) toasts.info('Scan cancelled', 'Showing partial results.');
		} catch (e) {
			toasts.error('Leftover scan failed', String(e));
		} finally {
			if (jobId) jobs.finish(jobId);
			jobId = null;
			scanning = false;
		}
	}

	function selectAll(checked: boolean) {
		selected = checked ? new Set(leftovers.map((i) => i.id)) : new Set();
	}

	function toggle(id: string) {
		const next = new Set(selected);
		if (next.has(id)) next.delete(id);
		else next.add(id);
		selected = next;
	}

	async function confirmUninstall() {
		const app = uninstallTarget;
		uninstallTarget = null;
		if (!app || uninstalling) return;
		uninstalling = true;
		uninstallNote = `Waiting for ${app.name}'s uninstaller to finish... If the app opens its own uninstaller window, follow it there.`;
		try {
			await uninstallApp(app.hive, app.keyPath);
			toasts.success(
				`Uninstalled ${app.name}`,
				'The app uninstaller finished. You can review leftovers in Leftover Finder.',
			);
			await loadApps();
		} catch (e) {
			toasts.error('Uninstall failed', String(e));
		} finally {
			uninstalling = false;
			uninstallNote = '';
		}
	}

	async function confirmClean() {
		confirmOpen = false;
		if (pending.length === 0) return;
		cleaning = true;
		const items = pending;
		const cleanJob = newJobId();
		jobId = cleanJob;
		jobs.start(cleanJob, 'Moving leftover folders to Purge Bin');
		try {
			const report = await cleanLeftovers(items, cleanJob);
			const removed = new Set(report.movedIds);
			leftovers = leftovers.filter((i) => !removed.has(i.id));
			selected = new Set();
			toasts.success(
				`Moved ${report.deletedCount} folder${report.deletedCount === 1 ? '' : 's'} to Purge Bin`,
				`${formatBytes(report.freedBytes)} freed${report.failedCount ? ` · ${report.failedCount} failed` : ''}`,
				{ actionLabel: 'Open Purge Bin', onAction: () => navigate('purgebin') },
			);
			if (report.failedCount > 0) {
				toasts.warning('Some folders were skipped', report.errors[0] ?? 'Folders in use or access denied.');
			}
		} catch (e) {
			toasts.error('Could not clean leftovers', String(e));
		} finally {
			jobs.finish(cleanJob);
			jobId = null;
			cleaning = false;
			pending = [];
		}
	}
</script>

<PageHeader
	title="Applications"
	subtitle="Installed programs and folders that no longer belong to any installed application."
>
	{#if tab === 'apps'}
		<Button variant="secondary" icon="refresh" loading={appsLoading} onclick={loadApps}>Refresh</Button>
	{:else if tab === 'store'}
		<Button variant="secondary" icon="refresh" loading={storeLoading} onclick={loadStore}>Refresh</Button>
	{:else}
		<Button
			variant={scanning ? 'secondary' : 'primary'}
			icon={scanning ? 'stop' : 'search'}
			loading={scanning && !jobId}
			onclick={scanning ? () => { if (jobId) jobs.cancel(jobId); } : startLeftoverScan}
		>
			{scanning ? 'Cancel scan' : 'Scan leftovers'}
		</Button>
	{/if}
</PageHeader>

<div class="tabs">
	<SegmentedControl
		value={tab}
		onChange={switchTab}
		options={[
			{ value: 'apps', label: 'Installed apps', icon: 'apps' },
			{ value: 'leftovers', label: 'Leftover Finder', icon: 'folder' },
			{ value: 'store', label: 'Store & bloatware', icon: 'grid' },
		]}
	/>
</div>

{#if tab === 'apps'}
	<div class="note">
		<Icon name="info" size={15} />
		{#if uninstallNote}
			<span>{uninstallNote}</span>
		{:else}
		<span>Uninstall launches the app's own uninstaller and refreshes this list when it finishes; review any left-behind folders in Leftover Finder. "Old install" flags apps installed longer ago than your unused-app threshold (Settings), based on registry install date — it is an estimate, not a usage log.</span>
		{/if}
	</div>
	<div class="toolbar">
		<SearchInput bind:value={appSearch} placeholder="Search installed apps..." />
			<span class="count">{filteredApps.length} of {apps.length} apps · {apps.filter((a) => a.unusedCandidate).length} old installs</span>
	</div>

	<Card padding="none">
		{#if appsLoading && apps.length === 0}
			<div class="loading-row"><span class="spinner"></span> Reading installed applications…</div>
		{:else if filteredApps.length === 0}
			<EmptyState
				icon="apps"
				title={apps.length === 0 ? 'No applications found' : 'No matching applications'}
				description={apps.length === 0 ? 'Installed programs from the Windows registry will appear here.' : 'Try a different search term.'}
			/>
		{:else}
			<div class="table">
				<div class="table-row head">
					<span>Application</span>
					<span>Version</span>
					<span>Publisher</span>
					<span class="right">Size</span>
					<span class="right">Action</span>
				</div>
				{#each filteredApps as app (app.id)}
					<div class="table-row">
						<div class="app-name">
							<span class="app-mark"><AppIcon path={app.displayIcon || app.installLocation} size={18} fallback="apps" /></span>
							<div class="app-text">
								<span class="name">
									{app.name}
									{#if app.requiresAdmin}<Badge variant="admin">Admin</Badge>{/if}
									{#if app.unusedCandidate}
										<Badge variant="caution" icon="clock">Old install{app.ageMonths !== null ? ` · ${app.ageMonths} mo` : ''}</Badge>
									{/if}
								</span>
								<span class="path mono" title={app.installLocation}>{app.installLocation || 'Install location not listed'}{app.installDate ? ` · installed ${app.installDate}` : ''}</span>
							</div>
						</div>
						<span class="mono">{app.version || '—'}</span>
						<span class="publisher">{app.publisher || '—'}</span>
						<span class="right tabular">{app.sizeBytes > 0 ? formatBytes(app.sizeBytes) : '—'}</span>
						<div class="right">
							<Button
								variant="ghost"
								size="sm"
								icon="cleanup"
								disabled={uninstalling}
								onclick={() => (uninstallTarget = app)}
							>Uninstall</Button>
						</div>
					</div>
				{/each}
			</div>
		{/if}
	</Card>
{:else if tab === 'store'}
	<div class="note">
		<Icon name="info" size={15} />
		<span>Store packages are read and removed through native Windows package APIs — no PowerShell. Windows shell/runtime packages are marked Protected and never removed; user apps are reinstallable from Microsoft Store. Removing may require restarting Revive PC Cleaner as administrator if Windows blocks it.</span>
	</div>
	<div class="toolbar">
		<div class="toolbar-left">
			<span class="count">{installedBloat.length} preinstalled app{installedBloat.length === 1 ? '' : 's'} from the curated list installed</span>
		</div>
	</div>
	{#if storeLoading && storeApps.length === 0}
		<Card>
			<div class="loading-row"><span class="spinner"></span> Reading Windows Store packages…</div>
		</Card>
	{:else}
		<div class="store-grid">
			<Card padding="none">
				<div class="group-head"><h2>Bloatware</h2><span class="count">Curated &amp; safe list</span></div>
				{#if installedBloat.length === 0}
					<EmptyState icon="shield-check" compact title="No curated bloatware detected" description="None of the preinstalled apps in our safe allowlist are installed for this user." />
				{:else}
					<div class="bloat-list">
						{#each installedBloat as item (item.packageName)}
							<div class="bloat-row">
								<span class="folder-icon"><Icon name="apps" size={17} /></span>
								<div class="item-info">
									<div class="item-name">{item.displayName} <Badge variant="neutral">{item.category}</Badge></div>
									<div class="item-path">{item.description}</div>
								</div>
								<Button variant="ghost" size="sm" icon="trash" disabled={removingBloat} onclick={() => (bloatTarget = item)}>Remove</Button>
							</div>
						{/each}
					</div>
				{/if}
			</Card>

			<Card padding="none">
				<div class="group-head"><h2>Store apps</h2><span class="count">{storeApps.length} packages</span></div>
				<div class="store-list">
					{#each storeApps as app (app.fullName)}
						<div class="bloat-row">
							<span class="folder-icon"><Icon name="grid" size={16} /></span>
							<div class="item-info">
								<div class="item-name">
									{app.name}
									{#if app.protected}
										<Badge variant="neutral">Protected</Badge>
									{/if}
								</div>
								<div class="item-path mono">{app.packageName} · {app.version}{app.publisher ? ` · ${app.publisher}` : ''}</div>
							</div>
							{#if app.protected}
								<span class="count">System</span>
							{:else}
								<Button variant="ghost" size="sm" icon="trash" disabled={removingStore} onclick={() => (storeTarget = app)}>Remove</Button>
							{/if}
						</div>
					{:else}
						<EmptyState icon="grid" compact title="No Store packages found" description="No MSIX/Store packages are installed for this user." />
					{/each}
				</div>
			</Card>
		</div>
	{/if}
{:else}
	{#if scanning || jobId}
		<JobProgress {jobId} fallbackPhase="Scanning leftover folders" />
	{/if}

	{#if !scannedLeftovers && !scanning}
		<Card>
			<EmptyState
				icon="folder"
				title="Find leftover folders"
				description="Scans AppData, ProgramData and Program Files for folders that do not match any installed application. Review results before cleaning."
			>
				<Button variant="primary" icon="spark" onclick={startLeftoverScan}>Scan leftovers</Button>
			</EmptyState>
		</Card>
	{:else if scannedLeftovers && leftovers.length === 0 && !scanning}
		<Card>
			<EmptyState
				icon="shield-check"
				title="No leftover folders found"
				description="Every detected folder matched an installed application."
			/>
		</Card>
	{:else if leftovers.length > 0}
		<div class="toolbar">
			<div class="toolbar-left">
				<Checkbox
					checked={selectedItems.length > 0 && selectedItems.length === leftovers.length}
					indeterminate={selectedItems.length > 0 && selectedItems.length < leftovers.length}
					onChange={selectAll}
					label="Select all leftovers"
				/>
				<span class="count">{leftovers.length} folder{leftovers.length === 1 ? '' : 's'} · {formatBytes(leftoversTotalBytes)}</span>
			</div>
			<Badge variant="caution" icon="alert">Review before cleaning</Badge>
		</div>
		<div class="leftovers">
			{#each leftovers as item (item.id)}
				<div class={`leftover-row${selected.has(item.id) ? ' selected' : ''}`}>
					<Checkbox checked={selected.has(item.id)} onChange={() => toggle(item.id)} label={`Select ${item.name}`} />
					<span class="folder-icon"><Icon name="folder" size={17} /></span>
					<div class="item-info">
						<div class="item-name">
								{item.name}
								<Badge variant={item.confidence === 'High' ? 'safe' : item.confidence === 'Medium' ? 'info' : 'caution'}>
									{item.confidence} confidence
								</Badge>
								<Badge variant="info">App: {item.sourceApp || item.name}</Badge>
						<Badge variant="neutral">{item.root}</Badge>
							</div>
							<div class="item-path mono" title={item.path}>{item.path} · {item.reason}</div>
					</div>
					<div class="item-meta">
						<span class="tabular">{item.fileCount} files</span>
						<span class="size tabular">{formatBytes(item.bytes)}</span>
					</div>
				</div>
			{/each}
		</div>
	{/if}
{/if}

{#if tab === 'leftovers' && selectedItems.length > 0}
	<div class="action-bar">
		<div class="ab-info">
			<span class="tabular">{selectedItems.length} selected</span>
			<span class="ab-bytes tabular">{formatBytes(selectedBytes)}</span>
		</div>
		<div class="ab-actions">
			<Button variant="ghost" size="sm" onclick={() => (selected = new Set())}>Clear</Button>
			<Button
				variant="primary"
				icon="folder"
				loading={cleaning}
				onclick={() => {
					pending = [...selectedItems];
					confirmOpen = true;
				}}
			>
				Move {selectedItems.length} to Purge Bin
			</Button>
		</div>
	</div>
{/if}

<Dialog
	open={storeTarget !== null}
	title={storeTarget ? `Remove ${storeTarget.name}?` : ''}
	message={storeTarget
		? `${storeTarget.packageName} will be removed for your user account. Installed data for this app is removed by Windows; you can reinstall it from Microsoft Store later.${storeTarget.publisher ? ` Publisher: ${storeTarget.publisher}.` : ''}`
		: ''}
	confirmLabel="Remove Store app"
	danger
	onCancel={() => (storeTarget = null)}
	onConfirm={confirmRemoveStore}
/>

<Dialog
	open={bloatTarget !== null}
	title={bloatTarget ? `Remove ${bloatTarget.displayName}?` : ''}
	message={bloatTarget
		? `${bloatTarget.description} This removes the app for your user account; you can reinstall it from Microsoft Store. If Windows blocks removal, restart Revive PC Cleaner as administrator and try again.`
		: ''}
	confirmLabel="Remove app"
	danger
	onCancel={() => (bloatTarget = null)}
	onConfirm={confirmRemoveBloat}
/>

<Dialog
	open={uninstallTarget !== null}
	title={uninstallTarget ? `Uninstall ${uninstallTarget.name}?` : ''}
	message={uninstallTarget
		? `The application's own uninstaller will open. Follow its prompts; when it finishes you stay on Installed apps and can review leftovers later in Leftover Finder.${uninstallTarget.requiresAdmin ? ' This app needs administrator rights — if Revive PC Cleaner is not elevated, restart it as administrator first.' : ''}`
		: ''}
	confirmLabel="Run uninstaller"
	danger
	onCancel={() => (uninstallTarget = null)}
	onConfirm={confirmUninstall}
/>

<Dialog
	open={confirmOpen}
	title="Move leftover folders to the Purge Bin?"
	message={`${pending.length} folder${pending.length === 1 ? '' : 's'} (${formatBytes(pending.reduce((sum, i) => sum + i.bytes, 0))}) will be moved to the Purge Bin. You can restore them from there if an application still needs them.`}
	confirmLabel="Move to Purge Bin"
	onCancel={() => (confirmOpen = false)}
	onConfirm={confirmClean}
/>

<style>
	.tabs {
		margin-bottom: var(--space-4);
	}

	.note {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 10px 12px;
		background: var(--accent-soft);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		font-size: var(--text-small);
		color: var(--text-2);
		margin-bottom: var(--space-4);
	}

	.note :global(svg) {
		color: var(--accent);
	}

	.toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		margin-bottom: var(--space-3);
		flex-wrap: wrap;
	}

	.toolbar-left {
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.count {
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
	}

	.table {
		display: flex;
		flex-direction: column;
	}

	.table-row {
		display: grid;
		grid-template-columns: minmax(0, 2.2fr) 0.6fr 1.1fr 0.7fr 96px;
		align-items: center;
		gap: 12px;
		padding: 10px 18px;
		border-bottom: 1px solid var(--hairline);
		font-size: var(--text-body-sm);
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.table-row:last-child {
		border-bottom: none;
	}

	.table-row:not(.head):hover {
		background: var(--surface-hover);
	}

	.table-row.head {
		font-size: var(--text-caption);
		font-weight: 500;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-3);
		background: var(--surface-2);
		padding-top: 9px;
		padding-bottom: 9px;
	}

	.app-name {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}

	.app-mark {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 30px;
		height: 30px;
		border-radius: 9px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		color: var(--accent);
		flex-shrink: 0;
	}

	.app-text {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.name {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.path {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.publisher {
		color: var(--text-2);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.right {
		text-align: right;
	}

	.loading-row {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 40px;
		color: var(--text-3);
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

	.leftovers {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.leftover-row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 12px 16px;
		background: var(--surface-1);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		transition:
			background-color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out);
	}

	.leftover-row:hover {
		background: var(--surface-hover);
	}

	.leftover-row.selected {
		background: var(--accent-soft);
		border-color: var(--hairline-strong);
	}

	.folder-icon {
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

	.item-info {
		flex: 1;
		min-width: 0;
	}

	.item-name {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.item-path {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		margin-top: 1px;
	}

	.item-meta {
		display: flex;
		align-items: center;
		gap: 14px;
		font-size: var(--text-small);
		color: var(--text-3);
		flex-shrink: 0;
	}

	.size {
		font-size: var(--text-body-sm);
		font-weight: 500;
		color: var(--text-2);
		min-width: 64px;
		text-align: right;
	}

	.action-bar {
		position: sticky;
		bottom: var(--space-4);
		z-index: 20;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		margin-top: var(--space-4);
		padding: 10px 12px 10px 16px;
		background: var(--surface-2);
		border: 1px solid var(--hairline-strong);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-2);
		animation: barUp var(--dur-base) var(--ease-out);
	}

	.store-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
		gap: var(--space-4);
		align-items: start;
	}

	.group-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		padding: 13px 18px;
		border-bottom: 1px solid var(--hairline);
	}

	.group-head h2 {
		font-size: var(--text-body);
		font-weight: 600;
	}

	.bloat-list,
	.store-list {
		display: flex;
		flex-direction: column;
		max-height: 520px;
		overflow-y: auto;
	}

	.bloat-row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 11px 18px;
		border-bottom: 1px solid var(--hairline);
	}

	.bloat-row:last-child {
		border-bottom: none;
	}

	@media (max-width: 1000px) {
		.store-grid {
			grid-template-columns: 1fr;
		}
	}

	.ab-info {
		display: flex;
		align-items: center;
		gap: 10px;
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.ab-bytes {
		color: var(--text-3);
		font-weight: 400;
	}

	.ab-actions {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@keyframes barUp {
		from {
			opacity: 0;
			transform: translateY(8px);
		}
	}
</style>
