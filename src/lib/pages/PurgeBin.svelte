<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Checkbox from '../ui/Checkbox.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import {
		deletePurgeBinEntry,
		emptyPurgeBin,
		listPurgeBin,
		prunePurgeBin,
		restorePurgeBin,
	} from '../api';
	import { settings } from '../stores/settings.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes, relativeTime } from '../format';
	import type { PageId, PurgeBinEntry } from '../types';

	let { navigate }: { navigate: (page: PageId) => void } = $props();

	let entries = $state<PurgeBinEntry[]>([]);
	let loading = $state(false);
	let working = $state(false);
	let selected = $state<Set<string>>(new Set());
	let deleteOpen = $state(false);
	let emptyOpen = $state(false);
	let pruneOpen = $state(false);

	let selectedItems = $derived(entries.filter((e) => selected.has(e.id)));
	let selectedBytes = $derived(selectedItems.reduce((sum, e) => sum + e.bytes, 0));
	let totalBytes = $derived(entries.reduce((sum, e) => sum + e.bytes, 0));

	onMount(load);

	async function load() {
		loading = true;
		try {
			entries = await listPurgeBin();
			const ids = new Set(entries.map((e) => e.id));
			selected = new Set([...selected].filter((id) => ids.has(id)));
		} catch (e) {
			toasts.error('Could not load Purge Bin', String(e));
		} finally {
			loading = false;
		}
	}

	function toggle(id: string) {
		const next = new Set(selected);
		if (next.has(id)) next.delete(id);
		else next.add(id);
		selected = next;
	}

	function toggleAll(checked: boolean) {
		selected = checked ? new Set(entries.map((e) => e.id)) : new Set();
	}

	async function restoreSelected() {
		if (working || selectedItems.length === 0) return;
		working = true;
		const items = [...selectedItems];
		let ok = 0;
		let failed = 0;
		for (const entry of items) {
			try {
				await restorePurgeBin(entry.id);
				ok++;
			} catch {
				failed++;
			}
		}
		toasts.success(
			`Restored ${ok} item${ok === 1 ? '' : 's'}`,
			failed ? `${failed} item${failed === 1 ? '' : 's'} could not be restored.` : 'Items were returned to their original locations.',
		);
		selected = new Set();
		working = false;
		await load();
	}

	async function restoreOne(entry: PurgeBinEntry) {
		if (working) return;
		working = true;
		try {
			const dest = await restorePurgeBin(entry.id);
			toasts.success(`Restored ${entry.originalName}`, `Returned to ${dest}`);
			await load();
		} catch (e) {
			toasts.error('Could not restore item', String(e));
		} finally {
			working = false;
		}
	}

	async function deleteSelected() {
		deleteOpen = false;
		if (working) return;
		working = true;
		const items = [...selectedItems];
		let ok = 0;
		let failed = 0;
		let firstError = '';
		for (const entry of items) {
			try {
				await deletePurgeBinEntry(entry.id);
				ok++;
			} catch (e) {
				failed++;
				if (!firstError) firstError = String(e);
			}
		}
		selected = new Set();
		working = false;
		if (failed > 0) {
			toasts.warning(
				`Deleted ${ok} item${ok === 1 ? '' : 's'}, kept ${failed}`,
				`${failed} item${failed === 1 ? '' : 's'} could not be removed and ${failed === 1 ? 'stays' : 'stay'} in the Purge Bin${firstError ? `: ${firstError}` : '.'}`,
			);
		} else {
			toasts.info(`Permanently deleted ${ok} item${ok === 1 ? '' : 's'}`);
		}
		await load();
	}

	async function emptyAll() {
		emptyOpen = false;
		if (working) return;
		working = true;
		try {
			const report = await emptyPurgeBin();
			if (report.failedCount > 0) {
				toasts.warning(
					'Some Purge Bin items could not be removed',
					`${report.deletedCount} deleted · ${formatBytes(report.freedBytes)} reclaimed · ${report.failedCount} kept and still listed${report.errors[0] ? ` (${report.errors[0]})` : ''}.`,
				);
			} else {
				toasts.success(
					'Purge Bin emptied',
					`${report.deletedCount} item${report.deletedCount === 1 ? '' : 's'} permanently deleted · ${formatBytes(report.freedBytes)} reclaimed.`,
				);
			}
			selected = new Set();
			await load();
		} catch (e) {
			toasts.error('Could not empty Purge Bin', String(e));
		} finally {
			working = false;
		}
	}

	async function pruneExpiredNow() {
		pruneOpen = false;
		if (working) return;
		working = true;
		try {
			const report = await prunePurgeBin();
			if (report.failedCount > 0) {
				toasts.warning(
					'Some expired Purge Bin items could not be removed',
					`${report.deletedCount} deleted · ${report.failedCount} kept and still listed.`,
				);
			} else if (report.deletedCount > 0) {
				toasts.success(
					'Expired Purge Bin items removed',
					`${report.deletedCount} item${report.deletedCount === 1 ? '' : 's'} older than ${settings.value.purgeBinRetentionDays} days permanently deleted.`,
				);
			} else {
				toasts.info('No expired items', 'Nothing in the Purge Bin is older than the retention limit yet.');
			}
			await load();
		} catch (e) {
			toasts.error('Could not remove expired items', String(e));
		} finally {
			working = false;
		}
	}
</script>

<PageHeader
	title="Purge Bin"
	subtitle="Cleaned files and folders wait here before being permanently deleted. Restore anything that is still needed."
>
	<Button variant="secondary" icon="refresh" loading={loading} onclick={load}>Refresh</Button>
	{#if settings.value.purgeBinRetentionDays > 0 && entries.length > 0}
		<Button variant="ghost" icon="clock" disabled={working} onclick={() => (pruneOpen = true)}>
			Remove expired
		</Button>
	{/if}
	{#if entries.length > 0}
		<Button variant="danger" icon="trash" loading={working} onclick={() => (emptyOpen = true)}>Empty bin</Button>
	{/if}
</PageHeader>

<div class="summary">
	<Icon name="info" size={15} />
	<span>
		{entries.length} item{entries.length === 1 ? '' : 's'} · {formatBytes(totalBytes)} waiting
		{#if settings.value.purgeBinRetentionDays > 0}
			· items older than {settings.value.purgeBinRetentionDays} days can be removed with <strong>Remove expired</strong>
		{:else}
			· automatic removal is off
		{/if}
	</span>
</div>

{#if entries.length === 0}
	<Card>
		<EmptyState
			icon="purgebin"
			title="Purge Bin is empty"
			description="Files and folders you clean from Smart Care, Cleanup and Leftover Finder are moved here first, so they can be restored before the bin is emptied."
		>
			<Button variant="primary" icon="spark" onclick={() => navigate('smartcare')}>Open Smart Care</Button>
		</EmptyState>
	</Card>
{:else}
	<div class="toolbar">
		<div class="toolbar-left">
			<Checkbox
				checked={selectedItems.length > 0 && selectedItems.length === entries.length}
				indeterminate={selectedItems.length > 0 && selectedItems.length < entries.length}
				onChange={toggleAll}
				label="Select all Purge Bin items"
			/>
			<span class="toolbar-count">{entries.length} item{entries.length === 1 ? '' : 's'}</span>
		</div>
		<span class="toolbar-note">Original locations are restored on restore</span>
	</div>

	<Card padding="none">
		<div class="entries">
			{#each entries as entry (entry.id)}
				<div class={`entry-row${selected.has(entry.id) ? ' selected' : ''}`}>
					<Checkbox checked={selected.has(entry.id)} onChange={() => toggle(entry.id)} label={`Select ${entry.originalName}`} />
					<span class="entry-icon"><Icon name={entry.entryType === 'dir' ? 'folder' : 'file'} size={17} /></span>
					<div class="entry-info">
						<div class="entry-name">
							{entry.originalName}
							<Badge variant="neutral">{entry.category}</Badge>
							{#if entry.source !== entry.category}
								<Badge variant="neutral">{entry.source}</Badge>
							{/if}
						</div>
						<div class="entry-path mono" title={entry.originalPath}>
							{entry.originalPath || 'Legacy entry · restores to the Restored folder'}
						</div>
					</div>
					<div class="entry-meta">
						<span class="entry-size tabular">{formatBytes(entry.bytes)}</span>
						<span class="entry-time">{relativeTime(entry.deletedAt)}</span>
					</div>
					<Button variant="secondary" size="sm" icon="restore" disabled={working} onclick={() => restoreOne(entry)}>
						Restore
					</Button>
				</div>
			{/each}
		</div>
	</Card>

	{#if selectedItems.length > 0}
		<div class="action-bar">
			<div class="ab-info">
				<span class="tabular">{selectedItems.length} selected</span>
				<span class="ab-bytes tabular">{formatBytes(selectedBytes)}</span>
			</div>
			<div class="ab-actions">
				<Button variant="ghost" size="sm" onclick={() => (selected = new Set())}>Clear</Button>
				<Button variant="secondary" icon="restore" onclick={restoreSelected} disabled={working}>Restore selected</Button>
				<Button variant="danger" icon="trash" onclick={() => (deleteOpen = true)} disabled={working}>Delete permanently</Button>
			</div>
		</div>
	{/if}
{/if}

<Dialog
	open={deleteOpen}
	title="Permanently delete selected items?"
	message={`${selectedItems.length} item${selectedItems.length === 1 ? '' : 's'} (${formatBytes(selectedBytes)}) will be deleted from the Purge Bin forever. This cannot be undone.`}
	confirmLabel="Delete forever"
	danger
	onCancel={() => (deleteOpen = false)}
	onConfirm={deleteSelected}
/>

<Dialog
	open={pruneOpen}
	title="Remove expired Purge Bin items?"
	message={`Items older than ${settings.value.purgeBinRetentionDays} days will be permanently deleted. Newer items stay restorable.`}
	confirmLabel="Remove expired"
	danger
	onCancel={() => (pruneOpen = false)}
	onConfirm={pruneExpiredNow}
/>

<Dialog
	open={emptyOpen}
	title="Empty the entire Purge Bin?"
	message={`All ${entries.length} item${entries.length === 1 ? '' : 's'} (${formatBytes(totalBytes)}) will be permanently deleted. This cannot be undone.`}
	confirmLabel="Empty Purge Bin"
	danger
	onCancel={() => (emptyOpen = false)}
	onConfirm={emptyAll}
/>

<style>
	.summary {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 10px 12px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		font-size: var(--text-small);
		color: var(--text-2);
		margin-bottom: var(--space-4);
	}

	.summary :global(svg) {
		color: var(--accent);
	}

	.toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		margin-bottom: var(--space-3);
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

	.entries {
		display: flex;
		flex-direction: column;
	}

	.entry-row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 12px 18px;
		border-bottom: 1px solid var(--hairline);
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.entry-row:last-child {
		border-bottom: none;
	}

	.entry-row:hover {
		background: var(--surface-hover);
	}

	.entry-row.selected {
		background: var(--accent-soft);
	}

	.entry-icon {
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

	.entry-info {
		flex: 1;
		min-width: 0;
	}

	.entry-name {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.entry-path {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		margin-top: 2px;
	}

	.entry-meta {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 1px;
		flex-shrink: 0;
	}

	.entry-size {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.entry-time {
		font-size: var(--text-caption);
		color: var(--text-3);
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

	@keyframes barUp {
		from {
			opacity: 0;
			transform: translateY(8px);
		}
	}
</style>
