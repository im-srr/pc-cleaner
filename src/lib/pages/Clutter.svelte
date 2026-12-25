<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Checkbox from '../ui/Checkbox.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import SegmentedControl from '../ui/SegmentedControl.svelte';
	import JobProgress from '../ui/JobProgress.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import { deleteClutter, newJobId, scanClutter } from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes } from '../format';
	import type { ClutterItem, PageId } from '../types';

	let { navigate: _navigate }: { navigate: (page: PageId) => void } = $props();

	let kind = $state<'large' | 'dev' | 'installers' | 'empty'>('large');
	let items = $state<ClutterItem[]>([]);
	let scannedKind = $state<string>('');
	let scanning = $state(false);
	let jobId = $state<string | null>(null);
	let selected = $state<Set<string>>(new Set());
	let confirmOpen = $state(false);
	let cleaning = $state(false);

	let selectedItems = $derived(items.filter((i) => selected.has(i.id)));
	let selectedBytes = $derived(selectedItems.reduce((s, i) => s + i.bytes, 0));
	let totalBytes = $derived(items.reduce((s, i) => s + i.bytes, 0));

	const LABELS: Record<string, string> = {
		large: 'Large files',
		dev: 'Dev caches',
		installers: 'Old installers',
		empty: 'Empty folders',
	};

	onMount(() => {
		startScan('large');
	});

	function switchKind(next: 'large' | 'dev' | 'installers' | 'empty') {
		kind = next;
		items = [];
		scannedKind = '';
		selected = new Set();
		startScan(next);
	}

	async function startScan(target: 'large' | 'dev' | 'installers' | 'empty' = kind) {
		if (scanning) return;
		scanning = true;
		selected = new Set();
		items = [];
		scannedKind = '';
		jobId = newJobId();
		jobs.start(jobId, `Scanning: ${LABELS[target]}`);
		try {
			const result = await scanClutter(target, jobId);
			if (kind === target) {
				items = result.data;
				scannedKind = target;
			}
			if (result.cancelled) toasts.info('Scan cancelled', 'Showing partial results.');
		} catch (e) {
			toasts.error('Scan failed', String(e));
		} finally {
			if (jobId) jobs.finish(jobId);
			jobId = null;
			scanning = false;
		}
	}

	function toggle(id: string) {
		const next = new Set(selected);
		if (next.has(id)) next.delete(id);
		else next.add(id);
		selected = next;
	}

	function toggleAll(checked: boolean) {
		selected = checked ? new Set(items.map((i) => i.id)) : new Set();
	}

	async function confirmDelete() {
		confirmOpen = false;
		if (cleaning || selectedItems.length === 0) return;
		cleaning = true;
		const chosen = [...selectedItems];
		const cleanJob = newJobId();
		jobId = cleanJob;
		jobs.start(cleanJob, 'Moving clutter to Purge Bin');
		try {
			const report = await deleteClutter(
				chosen.map((i) => ({ path: i.path, isDir: i.isDir, bytes: i.bytes, category: i.category })),
				cleanJob,
			);
			const removed = new Set(chosen.map((i) => i.id));
			items = items.filter((i) => !removed.has(i.id));
			selected = new Set();
			toasts.success(
				`Moved ${report.deletedCount} item${report.deletedCount === 1 ? '' : 's'} to Purge Bin`,
				`${formatBytes(report.freedBytes)} freed${report.failedCount ? ` · ${report.failedCount} skipped` : ''}`,
				{ actionLabel: 'Open Purge Bin', onAction: () => _navigate('purgebin') },
			);
			if (report.failedCount > 0) toasts.warning('Some items were skipped', report.errors[0]);
		} catch (e) {
			toasts.error('Could not clean clutter', String(e));
		} finally {
			jobs.finish(cleanJob);
			jobId = null;
			cleaning = false;
		}
	}
</script>

<PageHeader
	title="Clutter"
	subtitle="Large files, developer caches and forgotten installers that quietly consume disk space. Everything moves to the Purge Bin first."
>
	<Button
		variant="secondary"
		icon={scanning ? 'stop' : 'refresh'}
		loading={scanning && !jobId}
		onclick={scanning ? () => { if (jobId) jobs.cancel(jobId); } : () => startScan()}
	>
		{scanning ? 'Cancel scan' : 'Scan again'}
	</Button>
</PageHeader>

<div class="tabs">
	<SegmentedControl
		value={kind}
		onChange={switchKind}
		options={[
			{ value: 'large', label: 'Large files', icon: 'file' },
			{ value: 'dev', label: 'Dev caches', icon: 'cpu' },
			{ value: 'installers', label: 'Old installers', icon: 'disk' },
			{ value: 'empty', label: 'Empty folders', icon: 'folder' },
		]}
	/>
</div>

{#if scanning || jobId}
	<JobProgress {jobId} fallbackPhase={`Scanning ${LABELS[kind].toLowerCase()}`} />
{/if}

{#if scannedKind === kind && items.length > 0}
	<div class="toolbar">
		<div class="toolbar-left">
			<Checkbox
				checked={selectedItems.length > 0 && selectedItems.length === items.length}
				indeterminate={selectedItems.length > 0 && selectedItems.length < items.length}
				onChange={toggleAll}
				label="Select all clutter items"
			/>
			<span class="count">{items.length} item{items.length === 1 ? '' : 's'} · {formatBytes(totalBytes)}</span>
		</div>
		<span class="note">Min 50 MB for files · dev caches are rebuilt on demand · node_modules needs npm install</span>
	</div>
	<Card padding="none">
		<div class="list">
			{#each items as item (item.id)}
				<div class={`row${selected.has(item.id) ? ' selected' : ''}`}>
					<Checkbox checked={selected.has(item.id)} onChange={() => toggle(item.id)} label={`Select ${item.name}`} />
					<span class="icon"><Icon name={item.isDir ? 'folder' : 'file'} size={17} /></span>
					<div class="info">
						<div class="title-line">
							<span class="name">{item.name}</span>
							<Badge variant={item.category === 'node_modules' || item.category === 'old_installer' ? 'caution' : 'neutral'}>
								{LABELS[kind]}
							</Badge>
						</div>
						<div class="detail">{item.detail}</div>
						<div class="path mono" title={item.path}>{item.path}</div>
					</div>
					<span class="size tabular">{formatBytes(item.bytes)}</span>
				</div>
			{/each}
		</div>
	</Card>
{:else if scannedKind === kind && items.length === 0 && !scanning}
	<Card>
		<EmptyState
			icon="shield-check"
			title={`No ${LABELS[kind].toLowerCase()} found`}
			description={kind === 'large' ? 'No files larger than 50 MB were found in your user folders.' : kind === 'dev' ? 'No developer cache folders or node_modules above 10 MB were found.' : kind === 'empty' ? 'No empty folders were found in your user profile.' : 'No installer or archive files over 5 MB were found in Downloads.'}
		/>
	</Card>
{/if}

{#if selectedItems.length > 0}
	<div class="action-bar">
		<div class="ab-info">
			<span class="tabular">{selectedItems.length} selected</span>
			<span class="ab-bytes tabular">{formatBytes(selectedBytes)}</span>
		</div>
		<div class="ab-actions">
			<Button variant="ghost" size="sm" onclick={() => (selected = new Set())}>Clear</Button>
			<Button variant="primary" icon="cleanup" loading={cleaning} onclick={() => (confirmOpen = true)}>
				Move {selectedItems.length} to Purge Bin
			</Button>
		</div>
	</div>
{/if}

<Dialog
	open={confirmOpen}
	title="Move selected clutter to the Purge Bin?"
	message={`${selectedItems.length} item${selectedItems.length === 1 ? '' : 's'} (${formatBytes(selectedBytes)}) will be moved to the Purge Bin. You can restore them until the bin is emptied.`}
	confirmLabel="Move to Purge Bin"
	onCancel={() => (confirmOpen = false)}
	onConfirm={confirmDelete}
/>

<style>
	.tabs { margin-bottom: var(--space-4); }
	.toolbar { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); margin-bottom: var(--space-3); flex-wrap: wrap; }
	.toolbar-left { display: flex; align-items: center; gap: 10px; }
	.count { font-size: var(--text-body-sm); color: var(--text-2); }
	.note { font-size: var(--text-small); color: var(--text-3); }
	.list { display: flex; flex-direction: column; }
	.row { display: flex; align-items: center; gap: 12px; padding: 12px 18px; border-bottom: 1px solid var(--hairline); transition: background-color var(--dur-fast) var(--ease-out); }
	.row:last-child { border-bottom: none; }
	.row:hover { background: var(--surface-hover); }
	.row.selected { background: var(--accent-soft); }
	.icon { display: inline-flex; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 10px; background: var(--surface-2); color: var(--accent); flex-shrink: 0; }
	.info { flex: 1; min-width: 0; }
	.title-line { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
	.name { font-size: var(--text-body-sm); font-weight: 500; }
	.detail { font-size: var(--text-small); color: var(--text-2); margin-top: 1px; }
	.path { font-size: 11px; color: var(--text-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin-top: 1px; }
	.size { font-size: var(--text-body-sm); font-weight: 500; color: var(--text-2); white-space: nowrap; }
	.action-bar { position: sticky; bottom: var(--space-4); z-index: 20; display: flex; align-items: center; justify-content: space-between; gap: var(--space-4); margin-top: var(--space-4); padding: 10px 12px 10px 16px; background: var(--surface-2); border: 1px solid var(--hairline-strong); border-radius: var(--radius-lg); box-shadow: var(--shadow-2); animation: barUp var(--dur-base) var(--ease-out); }
	.ab-info { display: flex; align-items: center; gap: 10px; font-size: var(--text-body-sm); font-weight: 500; }
	.ab-bytes { color: var(--text-3); font-weight: 400; }
	.ab-actions { display: flex; align-items: center; gap: 8px; }
	@keyframes barUp { from { opacity: 0; transform: translateY(8px); } }
</style>
