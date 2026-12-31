<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Checkbox from '../ui/Checkbox.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import JobProgress from '../ui/JobProgress.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import { adminStatus, cleanCleanup, newJobId, restartElevated, scanCleanup } from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes } from '../format';
	import type { CleanupCategory, CleanupItem, PageId } from '../types';

	let { navigate }: { navigate: (page: PageId) => void } = $props();

	const CATEGORY_ICONS: Record<string, string> = {
		temp: 'cleanup',
		browsers: 'globe',
		update: 'refresh',
		crash: 'alert',
		quick_access: 'folder',
		recycle: 'restore',
	};

	let categories = $state<CleanupCategory[]>([]);
	let scanned = $state(false);
	let scanning = $state(false);
	let cleaning = $state(false);
	let cancelled = $state(false);
	let jobId = $state<string | null>(null);
	let selected = $state<Set<string>>(new Set());
	let isAdmin = $state(false);
	let confirmOpen = $state(false);
	let pendingItems = $state<CleanupItem[]>([]);

	let allItems = $derived(categories.flatMap((c) => c.items));
	let selectedItems = $derived(allItems.filter((i) => selected.has(i.id)));
	let selectedBytes = $derived(selectedItems.reduce((sum, i) => sum + i.bytes, 0));
	let totalBytes = $derived(categories.reduce((sum, c) => sum + c.totalBytes, 0));
	let adminSelected = $derived(selectedItems.some((i) => i.requiresAdmin));

	onMount(() => {
		adminStatus()
			.then((v) => (isAdmin = v))
			.catch(() => {});
		startScan();
	});

	function select(next: Set<string>) {
		selected = next;
	}

	function toggleItem(item: CleanupItem) {
		const next = new Set(selected);
		if (next.has(item.id)) next.delete(item.id);
		else next.add(item.id);
		select(next);
	}

	function categoryState(category: CleanupCategory): 'all' | 'some' | 'none' {
		const picked = category.items.filter((i) => selected.has(i.id)).length;
		if (picked === 0) return 'none';
		return picked === category.items.length ? 'all' : 'some';
	}

	function toggleCategory(category: CleanupCategory) {
		const next = new Set(selected);
		const state = categoryState(category);
		for (const item of category.items) {
			if (state === 'all') next.delete(item.id);
			else next.add(item.id);
		}
		select(next);
	}

	function toggleAll() {
		if (selectedItems.length === allItems.length) select(new Set());
		else select(new Set(allItems.map((i) => i.id)));
	}

	async function startScan() {
		if (scanning) return;
		scanning = true;
		cancelled = false;
		scanned = false;
		select(new Set());
		jobId = newJobId();
		jobs.start(jobId, 'Scanning junk files');
		try {
			const result = await scanCleanup(jobId);
			categories = result.data;
			scanned = true;
			if (result.cancelled) toasts.info('Scan cancelled', 'Showing partial results.');
		} catch (e) {
			toasts.error('Scan failed', String(e));
		} finally {
			if (jobId) jobs.finish(jobId);
			jobId = null;
			scanning = false;
		}
	}

	function requestClean() {
		if (selectedItems.length === 0) return;
		pendingItems = [...selectedItems];
		confirmOpen = true;
	}

	async function confirmClean() {
		confirmOpen = false;
		if (pendingItems.length === 0) return;
		cleaning = true;
		const items = pendingItems;
		const cleanJob = newJobId();
		jobId = cleanJob;
		jobs.start(cleanJob, 'Moving items to Purge Bin');
		try {
			const report = await cleanCleanup(items, isAdmin, cleanJob);
			const cleanedIds = new Set(report.movedIds);
			categories = categories
				.map((cat) => {
					const remaining = cat.items.filter((i) => !cleanedIds.has(i.id));
					return {
						...cat,
						items: remaining,
						totalBytes: remaining.reduce((sum, i) => sum + i.bytes, 0),
					};
				})
				.filter((cat) => cat.items.length > 0);
			select(new Set());
			toasts.success(
				`Moved ${report.deletedCount} item${report.deletedCount === 1 ? '' : 's'} to Purge Bin`,
				`${formatBytes(report.freedBytes)} freed${report.failedCount ? ` · ${report.failedCount} skipped (in use or access denied)` : ''}`,
				{ actionLabel: 'Open Purge Bin', onAction: () => navigate('purgebin') },
			);
			if (report.errors.length > 0) {
				toasts.warning('Some items were skipped', report.errors[0]);
			}
		} catch (e) {
			toasts.error('Cleanup failed', String(e));
		} finally {
			jobs.finish(cleanJob);
			jobId = null;
			cleaning = false;
			pendingItems = [];
		}
	}

	async function runElevated() {
		try {
			await restartElevated();
		} catch (e) {
			toasts.error('Could not restart as administrator', String(e));
		}
	}
</script>

<PageHeader
	title="Cleanup"
	subtitle="Temporary files, browser caches and Windows leftovers. Cleaned items move to the Purge Bin first, so they can be restored. Temp files locked by running apps are skipped automatically; anything that fails stays listed with the reason. Windows and apps may recreate small temp/shader caches after cleaning."
>
	<Button
		variant="secondary"
		icon={scanning ? 'stop' : 'refresh'}
		loading={scanning && !jobId}
		onclick={scanning ? () => { cancelled = true; if (jobId) jobs.cancel(jobId); } : startScan}
	>
		{scanning ? 'Cancel scan' : 'Scan again'}
	</Button>
</PageHeader>

{#if !isAdmin}
	<div class="banner">
		<span class="banner-icon"><Icon name="shield" size={17} /></span>
		<div class="banner-text">
			<strong>Some categories need administrator rights</strong>
			<span>Windows Update cache, system temp files and system minidumps are skipped until you restart elevated.</span>
		</div>
		<Button variant="secondary" size="sm" icon="shield" onclick={runElevated}>Restart as administrator</Button>
	</div>
{/if}

{#if scanning || jobId}
	<JobProgress {jobId} fallbackPhase="Scanning junk files" onCancel={() => (cancelled = true)} />
{/if}

{#if scanned && categories.length > 0}
	<div class="toolbar">
		<div class="toolbar-left">
			<Checkbox
				checked={allItems.length > 0 && selectedItems.length === allItems.length}
				indeterminate={selectedItems.length > 0 && selectedItems.length < allItems.length}
				onChange={toggleAll}
				label="Select all cleanup items"
			/>
			<span class="toolbar-count">
				{allItems.length} item{allItems.length === 1 ? '' : 's'} · {formatBytes(totalBytes)} found
			</span>
		</div>
		<span class="toolbar-note">Scans never follow symlinks and skip files in use</span>
	</div>
{/if}

{#if !scanned && !scanning}
	<Card>
		<EmptyState
			icon="cleanup"
			title="No scan results yet"
			description="Run a scan to find temporary files, browser caches, update leftovers and shader caches that can be safely recreated."
		>
			<Button variant="primary" icon="spark" onclick={startScan}>Scan for junk</Button>
		</EmptyState>
	</Card>
{:else if scanned && categories.length === 0 && !scanning}
	<Card>
		<EmptyState
			icon="shield-check"
			title="Nothing to clean right now"
			description="No reclaimable junk was found. You can scan again after using your browsers or installing updates."
		/>
	</Card>
{:else}
	<div class="categories">
		{#each categories as category (category.id)}
			<Card padding="none">
				<div class="cat-head">
					<Checkbox
						checked={categoryState(category) === 'all'}
						indeterminate={categoryState(category) === 'some'}
						onChange={() => toggleCategory(category)}
						label={`Select ${category.name}`}
					/>
					<span class="cat-icon"><Icon name={CATEGORY_ICONS[category.id] ?? 'cleanup'} size={18} /></span>
					<div class="cat-info">
						<div class="cat-title-row">
							<h2>{category.name}</h2>
							<Badge variant={category.risk === 'caution' ? 'caution' : 'safe'}>
								{category.risk === 'caution' ? 'Review' : 'Safe'}
							</Badge>
							{#if category.requiresAdmin}
								<Badge variant="admin" icon={isAdmin ? 'shield-check' : 'shield'}>
									{isAdmin ? 'Admin ready' : 'Admin required'}
								</Badge>
							{/if}
						</div>
						<p>{category.description}</p>
					</div>
					<div class="cat-total tabular">{formatBytes(category.totalBytes)}</div>
				</div>

				<div class="items">
					{#each category.items as item (item.id)}
						<div class={`item-row${selected.has(item.id) ? ' selected' : ''}`}>
							<Checkbox
								checked={selected.has(item.id)}
								onChange={() => toggleItem(item)}
								label={`Select ${item.label}`}
							/>
							<div class="item-info">
								<div class="item-name">{item.label}</div>
								<div class="item-path mono" title={item.path}>{item.path || 'Recycle Bin on this PC'}</div>
							</div>
							<div class="item-side">
								{#if item.requiresAdmin}
									<Badge variant="admin">{isAdmin ? 'Admin' : 'Admin required'}</Badge>
								{/if}
								{#if item.risk === 'caution'}
									<Badge variant="caution">Review</Badge>
								{/if}
								<span class="item-size tabular">{formatBytes(item.bytes)}</span>
							</div>
						</div>
					{/each}
				</div>
			</Card>
		{/each}
	</div>
{/if}

{#if selectedItems.length > 0}
	<div class="action-bar">
		<div class="ab-info">
			<span class="ab-count tabular">{selectedItems.length} selected</span>
			<span class="ab-bytes tabular">{formatBytes(selectedBytes)}</span>
			{#if adminSelected && !isAdmin}
				<span class="ab-warn"><Icon name="shield" size={14} /> Some items need admin</span>
			{/if}
		</div>
		<div class="ab-actions">
			<Button variant="ghost" size="sm" onclick={() => select(new Set())}>Clear</Button>
			<Button variant="primary" icon="cleanup" loading={cleaning} onclick={requestClean}>
				Clean {selectedItems.length} · {formatBytes(selectedBytes)}
			</Button>
		</div>
	</div>
{/if}

<Dialog
	open={confirmOpen}
	title="Move selected items to the Purge Bin?"
	message={`${pendingItems.length} item${pendingItems.length === 1 ? '' : 's'} (${formatBytes(pendingItems.reduce((sum, i) => sum + i.bytes, 0))}) will be moved to the Purge Bin. You can restore them from there until the bin is emptied.`}
	confirmLabel={`Move to Purge Bin`}
	onCancel={() => (confirmOpen = false)}
	onConfirm={confirmClean}
/>

<style>
	.banner {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: 12px 14px;
		background: var(--accent-soft);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		margin-bottom: var(--space-4);
	}

	.banner-icon {
		display: inline-flex;
		color: var(--accent);
		flex-shrink: 0;
	}

	.banner-text {
		flex: 1;
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.banner-text strong {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.banner-text span {
		font-size: var(--text-small);
		color: var(--text-2);
	}

	.toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		margin-bottom: var(--space-3);
		flex-wrap: wrap;
	}

	.toolbar-left {
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.toolbar-count {
		font-size: var(--text-body-sm);
		color: var(--text-2);
	}

	.toolbar-note {
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.categories {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
	}

	.cat-head {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 16px 18px;
		border-bottom: 1px solid var(--hairline);
	}

	.cat-head > :global(label) {
		margin-top: 7px;
	}

	.cat-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 34px;
		height: 34px;
		border-radius: 10px;
		background: var(--accent-soft);
		color: var(--accent);
		flex-shrink: 0;
	}

	.cat-info {
		flex: 1;
		min-width: 0;
	}

	.cat-title-row {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.cat-title-row h2 {
		font-size: var(--text-lead);
		font-weight: 600;
		line-height: 22px;
	}

	.cat-info p {
		margin-top: 2px;
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.cat-total {
		font-size: var(--text-lead);
		font-weight: 600;
		color: var(--text);
		white-space: nowrap;
		margin-top: 5px;
	}

	.items {
		display: flex;
		flex-direction: column;
	}

	.item-row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 11px 18px;
		border-bottom: 1px solid var(--hairline);
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.item-row:last-child {
		border-bottom: none;
	}

	.item-row:hover {
		background: var(--surface-hover);
	}

	.item-row.selected {
		background: var(--accent-soft);
	}

	.item-info {
		flex: 1;
		min-width: 0;
	}

	.item-name {
		font-size: var(--text-body-sm);
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.item-path {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		margin-top: 1px;
	}

	.item-side {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}

	.item-size {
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

	.ab-info {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
		flex-wrap: wrap;
	}

	.ab-count {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.ab-bytes {
		font-size: var(--text-body-sm);
		color: var(--text-3);
	}

	.ab-warn {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: var(--text-small);
		color: var(--warning);
	}

	.ab-actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}

	@keyframes barUp {
		from {
			opacity: 0;
			transform: translateY(8px);
		}
	}
</style>
