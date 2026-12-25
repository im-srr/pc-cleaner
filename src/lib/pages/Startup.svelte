<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import SearchInput from '../ui/SearchInput.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import {
		adminStatus,
		listStartup,
		openStartupLocation,
		removeStartup,
		setStartupEnabled,
	} from '../api';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes } from '../format';
	import type { PageId, StartupItem } from '../types';

	let { navigate: _navigate }: { navigate: (page: PageId) => void } = $props();

	let items = $state<StartupItem[]>([]);
	let loading = $state(false);
	let isAdmin = $state(false);
	let search = $state('');
	let busyId = $state<string | null>(null);
	let removeTarget = $state<StartupItem | null>(null);

	let filtered = $derived.by(() => {
		const q = search.trim().toLowerCase();
		if (!q) return items;
		return items.filter(
			(i) =>
				i.name.toLowerCase().includes(q) ||
				i.command.toLowerCase().includes(q) ||
				i.source.toLowerCase().includes(q),
		);
	});
	let enabledCount = $derived(items.filter((i) => i.enabled).length);
	let missingCount = $derived(items.filter((i) => !i.exeExists).length);
	let adminCount = $derived(items.filter((i) => i.requiresAdmin).length);

	onMount(() => {
		adminStatus().then((v) => (isAdmin = v)).catch(() => {});
		load();
	});

	async function load() {
		loading = true;
		try {
			items = await listStartup();
		} catch (e) {
			toasts.error('Could not read startup items', String(e));
		} finally {
			loading = false;
		}
	}

	async function toggle(item: StartupItem, enabled: boolean) {
		if (busyId) return;
		busyId = item.id;
		items = items.map((i) => (i.id === item.id ? { ...i, enabled } : i));
		try {
			await setStartupEnabled(item, enabled);
		} catch (e) {
			items = items.map((i) => (i.id === item.id ? { ...i, enabled: !enabled } : i));
			toasts.error('Could not update startup item', String(e));
		} finally {
			busyId = null;
		}
	}

	async function confirmRemove() {
		const item = removeTarget;
		removeTarget = null;
		if (!item || busyId) return;
		busyId = item.id;
		try {
			await removeStartup(item);
			items = items.filter((i) => i.id !== item.id);
			toasts.success(
				`Removed ${item.name} from startup`,
				item.kind === 'folder'
					? 'The startup shortcut was moved to the Purge Bin and can be restored.'
					: 'A registry backup was saved before removing the entry.',
			);
		} catch (e) {
			toasts.error('Could not remove startup item', String(e));
		} finally {
			busyId = null;
		}
	}

	async function openLocation(item: StartupItem) {
		try {
			await openStartupLocation(item);
		} catch (e) {
			toasts.error('Could not open location', String(e));
		}
	}
</script>

<PageHeader
	title="Startup"
	subtitle="Programs that start with Windows. Disable to keep them installed but stop them launching; removing an entry is backed up and reversible."
>
	<Button variant="secondary" icon="refresh" loading={loading} onclick={load}>Refresh</Button>
</PageHeader>

<div class="summary-row">
	<Badge variant="info">{enabledCount} enabled</Badge>
	<Badge variant="neutral">{items.length} total</Badge>
	{#if missingCount > 0}<Badge variant="caution" icon="alert">{missingCount} missing target</Badge>{/if}
	{#if adminCount > 0 && !isAdmin}
		<span class="admin-hint"><Icon name="shield" size={14} /> {adminCount} entries need administrator rights</span>
	{/if}
	<div class="search-wrap"><SearchInput bind:value={search} placeholder="Search startup items..." /></div>
</div>

{#if loading && items.length === 0}
	<Card>
		<div class="loading"><span class="spinner"></span> Reading startup locations…</div>
	</Card>
{:else if items.length === 0}
	<Card>
		<EmptyState
			icon="power"
			title="No startup items found"
			description="Nothing is registered in the Run/RunOnce keys or the Startup folders for this user or machine."
		/>
	</Card>
{:else if filtered.length === 0}
	<Card>
		<EmptyState icon="search" title="No matching startup items" description="Try a different search term." />
	</Card>
{:else}
	<Card padding="none">
		<div class="list">
			{#each filtered as item (item.id)}
				<div class={`row${!item.enabled ? ' off' : ''}`}>
					<span class={`icon${!item.enabled ? ' dim' : ''}`}><Icon name={item.kind === 'folder' ? 'folder' : 'power'} size={17} /></span>
					<div class="info">
						<div class="title-line">
							<span class="name">{item.name}</span>
							<Badge variant="neutral">{item.source}</Badge>
							{#if item.requiresAdmin}<Badge variant="admin">{isAdmin ? 'Admin' : 'Admin required'}</Badge>{/if}
							{#if !item.exeExists}<Badge variant="caution" icon="alert">Missing target</Badge>{/if}
							{#if !item.enabled}<Badge variant="neutral">Disabled</Badge>{/if}
						</div>
						<div class="command mono" title={item.command}>{item.command}</div>
						<div class="meta">
							<span>{item.enabled ? 'Starts with Windows' : 'Will not start'}</span>
							{#if item.fileSize > 0}<span>· {formatBytes(item.fileSize)}</span>{/if}
						</div>
					</div>
					<div class="actions">
						<Button
							variant="ghost"
							size="sm"
							icon="external"
							title="Open file location"
							ariaLabel={`Open file location for ${item.name}`}
							onclick={() => openLocation(item)}
						/>
						<Button
							variant="ghost"
							size="sm"
							icon="trash"
							title="Remove startup entry"
							ariaLabel={`Remove ${item.name} from startup`}
							disabled={busyId === item.id}
							onclick={() => (removeTarget = item)}
						/>
						<Toggle
							checked={item.enabled}
							label={`${item.enabled ? 'Disable' : 'Enable'} ${item.name}`}
							disabled={busyId === item.id}
							onChange={(v) => toggle(item, v)}
						/>
					</div>
				</div>
			{/each}
		</div>
	</Card>
{/if}

<Dialog
	open={removeTarget !== null}
	title={removeTarget ? `Remove "${removeTarget.name}" from startup?` : ''}
	message={removeTarget
		? removeTarget.kind === 'folder'
			? 'The startup shortcut will be moved to the Purge Bin so it can be restored later.'
			: 'A native registry backup of the startup key will be saved first, then the value is removed. The program stays installed.'
		: ''}
	confirmLabel="Remove entry"
	danger
	onCancel={() => (removeTarget = null)}
	onConfirm={confirmRemove}
/>

<style>
	.summary-row {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		margin-bottom: var(--space-4);
	}

	.search-wrap {
		margin-left: auto;
		flex: 1;
		display: flex;
		justify-content: flex-end;
	}

	.admin-hint {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: var(--text-small);
		color: var(--warning);
	}

	.list {
		display: flex;
		flex-direction: column;
	}

	.row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 12px 18px;
		border-bottom: 1px solid var(--hairline);
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.row:last-child {
		border-bottom: none;
	}

	.row:hover {
		background: var(--surface-hover);
	}

	.row.off {
		opacity: 0.72;
	}

	.icon {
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

	.icon.dim {
		background: var(--surface-2);
		color: var(--text-3);
	}

	.info {
		flex: 1;
		min-width: 0;
	}

	.title-line {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
	}

	.name {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.command {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		margin-top: 2px;
	}

	.meta {
		display: flex;
		gap: 6px;
		font-size: var(--text-caption);
		color: var(--text-3);
		margin-top: 2px;
	}

	.actions {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-shrink: 0;
	}

	.loading {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 40px;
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
</style>
