<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import { clearActivity, listActivity, openReleases } from '../api';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes, relativeTime } from '../format';
	import type { ActivityEntry, PageId } from '../types';

	let { navigate }: { navigate: (page: PageId) => void } = $props();

	const KIND_ICONS: Record<string, string> = {
		cleanup: 'cleanup',
		leftover: 'folder',
		registry: 'registry',
		restore: 'restore',
		purgebin: 'purgebin',
	};

	let entries = $state<ActivityEntry[]>([]);
	let loading = $state(false);
	let clearOpen = $state(false);

	onMount(load);

	async function load() {
		loading = true;
		try {
			entries = await listActivity(300);
		} catch (e) {
			toasts.error('Could not load activity', String(e));
		} finally {
			loading = false;
		}
	}

	async function confirmClear() {
		clearOpen = false;
		try {
			await clearActivity();
			entries = [];
			toasts.info('Activity history cleared');
		} catch (e) {
			toasts.error('Could not clear activity', String(e));
		}
	}

	async function openReleasesSafe() {
		try {
			await openReleases();
		} catch {
			// ignore
		}
	}
</script>

<PageHeader
	title="Activity"
	subtitle="A local history of cleanups, registry fixes, restores and permanent deletions. Stored on this PC only."
>
	<Button variant="secondary" icon="refresh" loading={loading} onclick={load}>Refresh</Button>
	{#if entries.length > 0}
		<Button variant="ghost" icon="trash" onclick={() => (clearOpen = true)}>Clear history</Button>
	{/if}
</PageHeader>

{#if entries.length === 0 && !loading}
	<Card>
		<EmptyState
			icon="activity"
			title="No activity yet"
			description="Completed scans, cleanups and restores are recorded here with the amount of space reclaimed. Entries never leave your PC."
		>
			<Button variant="primary" icon="spark" onclick={() => navigate('smartcare')}>Open Smart Care</Button>
			<Button variant="secondary" icon="external" onclick={openReleasesSafe}>Visit project releases</Button>
		</EmptyState>
	</Card>
{:else}
	<Card padding="none">
		<div class="timeline">
			{#each entries as entry (entry.id)}
				<div class="row">
					<span class="icon"><Icon name={KIND_ICONS[entry.kind] ?? 'activity'} size={17} /></span>
					<div class="info">
						<div class="title-row">
							<span class="title">{entry.title}</span>
							{#if entry.bytesFreed > 0}
								<Badge variant="safe">{formatBytes(entry.bytesFreed)} freed</Badge>
							{/if}
							{#if entry.itemCount > 0}
								<Badge variant="neutral">{entry.itemCount} item{entry.itemCount === 1 ? '' : 's'}</Badge>
							{/if}
						</div>
						<div class="detail">{entry.detail}</div>
						{#if entry.errors.length > 0}
							<div class="errors">{entry.errors[0]}{entry.errors.length > 1 ? ` (+${entry.errors.length - 1} more)` : ''}</div>
						{/if}
						{#if entry.backupPath}
							<div class="backup mono" title={entry.backupPath}>Backup: {entry.backupPath}</div>
						{/if}
					</div>
					<span class="time" title={new Date(entry.timestamp * 1000).toLocaleString()}>{relativeTime(entry.timestamp)}</span>
				</div>
			{/each}
		</div>
	</Card>
{/if}

<Dialog
	open={clearOpen}
	title="Clear activity history?"
	message="All saved cleanup and restore history will be removed from this PC. Your Purge Bin and registry backups are not affected."
	confirmLabel="Clear history"
	danger
	onCancel={() => (clearOpen = false)}
	onConfirm={confirmClear}
/>

<style>
	.timeline {
		display: flex;
		flex-direction: column;
	}

	.row {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 14px 18px;
		border-bottom: 1px solid var(--hairline);
	}

	.row:last-child {
		border-bottom: none;
	}

	.icon {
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

	.info {
		flex: 1;
		min-width: 0;
	}

	.title-row {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.title {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.detail {
		margin-top: 2px;
		font-size: var(--text-small);
		color: var(--text-2);
	}

	.errors {
		margin-top: 4px;
		font-size: var(--text-caption);
		color: var(--warning);
	}

	.backup {
		margin-top: 3px;
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.time {
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
		padding-top: 6px;
	}
</style>
