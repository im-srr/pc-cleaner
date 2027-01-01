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
	import {
		adminStatus,
		cleanRegistry,
		listRegistryBackups,
		newJobId,
		restartElevated,
		restoreRegistryBackup,
		scanRegistry,
	} from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes, formatDate, relativeTime } from '../format';
	import type { PageId, RegistryBackupInfo, RegistryIssue } from '../types';

	let { navigate }: { navigate: (page: PageId) => void } = $props();

	let tab = $state<'issues' | 'backups'>('issues');
	let issues = $state<RegistryIssue[]>([]);
	let scanned = $state(false);
	let scanning = $state(false);
	let jobId = $state<string | null>(null);
	let selected = $state<Set<string>>(new Set());
	let isAdmin = $state(false);
	let fixing = $state(false);
	let fixJobId = $state<string | null>(null);
	let confirmOpen = $state(false);
	let pending = $state<RegistryIssue[]>([]);

	let backups = $state<RegistryBackupInfo[]>([]);
	let backupsLoading = $state(false);
	let restoreTarget = $state<RegistryBackupInfo | null>(null);
	let restoreOpen = $state(false);

	let groups = $derived.by(() => {
		const map = new Map<string, RegistryIssue[]>();
		for (const issue of issues) {
			const list = map.get(issue.category) ?? [];
			list.push(issue);
			map.set(issue.category, list);
		}
		return [...map.entries()].map(([category, items]) => ({ category, items }));
	});
	let selectedItems = $derived(issues.filter((i) => selected.has(i.id)));
	let needsAdminSelected = $derived(selectedItems.some((i) => i.requiresAdmin));
	let selectedAdminCount = $derived(selectedItems.filter((i) => i.requiresAdmin).length);

	onMount(() => {
		adminStatus()
			.then((v) => (isAdmin = v))
			.catch(() => {});
		startScan();
	});

	async function openBackups() {
		backupsLoading = true;
		try {
			backups = await listRegistryBackups();
		} catch (e) {
			toasts.error('Could not load registry backups', String(e));
		} finally {
			backupsLoading = false;
		}
	}

	function switchTab(next: 'issues' | 'backups') {
		tab = next;
		if (next === 'backups') openBackups();
	}

	async function startScan() {
		if (scanning) return;
		scanning = true;
		scanned = false;
		selected = new Set();
		jobId = newJobId();
		jobs.start(jobId, 'Scanning registry entries');
		try {
			const result = await scanRegistry(jobId);
			issues = result.data;
			scanned = true;
			if (result.cancelled) toasts.info('Scan cancelled', 'Showing partial results.');
		} catch (e) {
			toasts.error('Registry scan failed', String(e));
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

	function toggleGroup(items: RegistryIssue[]) {
		const next = new Set(selected);
		const all = items.every((i) => next.has(i.id));
		for (const item of items) {
			if (all) next.delete(item.id);
			else next.add(item.id);
		}
		selected = next;
	}

	function requestFix() {
		if (selectedItems.length === 0) return;
		if (needsAdminSelected && !isAdmin) {
			toasts.warning(
				'Administrator rights required',
				`${selectedAdminCount} selected entr${selectedAdminCount === 1 ? 'y needs' : 'ies need'} administrator rights. Restart as administrator or deselect them.`,
			);
			return;
		}
		pending = [...selectedItems];
		confirmOpen = true;
	}

	async function confirmFix() {
		confirmOpen = false;
		if (pending.length === 0) return;
		fixing = true;
		const items = pending;
		const job = newJobId();
		fixJobId = job;
		jobs.start(job, 'Fixing registry entries');
		try {
			const report = await cleanRegistry(items, isAdmin, job);
			const removed = new Set(report.movedIds);
			issues = issues.filter((i) => !removed.has(i.id));
			selected = new Set();
			if (report.deletedCount > 0) {
				toasts.success(
					`Fixed ${report.deletedCount} registry entr${report.deletedCount === 1 ? 'y' : 'ies'}`,
					report.backupPath
						? 'Registry backup saved before changes. You can restore it from Backups.'
						: `${report.failedCount} failed`,
				);
			}
			if (report.failedCount > 0) {
				toasts.warning(`${report.failedCount} entr${report.failedCount === 1 ? 'y' : 'ies'} could not be removed`, report.errors[0]);
			}
		} catch (e) {
			toasts.error('Could not fix registry entries', String(e));
		} finally {
			jobs.finish(job);
			if (fixJobId === job) fixJobId = null;
			fixing = false;
			pending = [];
		}
	}

	function askRestore(backup: RegistryBackupInfo) {
		if (!isAdmin) {
			toasts.warning('Administrator rights required', 'Restart Revive PC Cleaner as administrator to restore registry backups.');
			return;
		}
		restoreTarget = backup;
		restoreOpen = true;
	}

	async function confirmRestore() {
		restoreOpen = false;
		const backup = restoreTarget;
		restoreTarget = null;
		if (!backup) return;
		try {
			await restoreRegistryBackup(backup.id);
			toasts.success('Registry backup restored', 'The saved registry values were imported back.');
		} catch (e) {
			toasts.error('Could not restore backup', String(e));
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
	title="Registry"
	subtitle="Find uninstall entries, startup items and App Paths that point to files that no longer exist. A native backup is saved before anything is deleted and can be restored from the Backups tab."
>
	{#if tab === 'issues'}
		<Button
			variant="secondary"
			icon={scanning ? 'stop' : 'refresh'}
			loading={scanning && !jobId}
			onclick={scanning ? () => { if (jobId) jobs.cancel(jobId); } : startScan}
		>
			{scanning ? 'Cancel scan' : 'Scan again'}
		</Button>
	{:else}
		<Button variant="secondary" icon="refresh" loading={backupsLoading} onclick={openBackups}>Refresh</Button>
	{/if}
</PageHeader>

<div class="tabs">
	<SegmentedControl
		value={tab}
		onChange={switchTab}
		options={[
			{ value: 'issues', label: 'Issues', icon: 'registry' },
			{ value: 'backups', label: 'Backups', icon: 'shield' },
		]}
	/>
</div>

{#if !isAdmin}
	<div class="banner">
		<span class="banner-icon"><Icon name="shield" size={17} /></span>
		<div class="banner-text">
			<strong>Administrator rights unlock system-wide fixes</strong>
			<span>Local user entries can be fixed now. Entries under HKEY_LOCAL_MACHINE need an elevated restart.</span>
		</div>
		<Button variant="secondary" size="sm" icon="shield" onclick={runElevated}>Restart as administrator</Button>
	</div>
{/if}

{#if tab === 'issues'}
	{#if scanning || jobId}
		<JobProgress {jobId} fallbackPhase="Scanning registry entries" />
	{/if}
	{#if fixing || fixJobId}
		<JobProgress jobId={fixJobId} fallbackPhase="Fixing registry entries" />
	{/if}

	{#if !scanned && !scanning}
		<Card>
			<EmptyState
				icon="registry"
				title="Registry has not been scanned yet"
				description="Find orphaned uninstall entries, invalid startup items and App Paths that point to missing programs."
			>
				<Button variant="primary" icon="spark" onclick={startScan}>Scan registry</Button>
			</EmptyState>
		</Card>
	{:else if scanned && issues.length === 0 && !scanning}
		<Card>
			<EmptyState
				icon="shield-check"
				title="No registry issues found"
				description="Uninstall entries, startup items and App Paths all point to existing targets."
			/>
		</Card>
	{:else if issues.length > 0}
		<div class="groups">
			{#each groups as group (group.category)}
				<Card padding="none">
					<div class="group-head">
						<Checkbox
							checked={group.items.every((i) => selected.has(i.id))}
							indeterminate={group.items.some((i) => selected.has(i.id)) && !group.items.every((i) => selected.has(i.id))}
							onChange={() => toggleGroup(group.items)}
							label={`Select ${group.category}`}
						/>
						<h2>{group.category}</h2>
						<Badge variant="neutral">{group.items.length}</Badge>
						<span class="group-admin">
							{group.items.filter((i) => i.requiresAdmin).length > 0 ? 'Includes admin entries' : 'User entries only'}
						</span>
					</div>
					<div class="items">
						{#each group.items as issue (issue.id)}
							<div class={`item-row${selected.has(issue.id) ? ' selected' : ''}`}>
								<Checkbox checked={selected.has(issue.id)} onChange={() => toggle(issue.id)} label={`Select ${issue.label}`} />
								<div class="item-info">
									<div class="item-name">
										{issue.label}
										{#if issue.valueName}<span class="muted"> · value {issue.valueName}</span>{/if}
									</div>
									<div class="item-detail">{issue.detail}</div>
									<div class="item-key mono" title={`${issue.hive}\\${issue.keyPath}`}>{issue.hive}\{issue.keyPath}</div>
								</div>
								<div class="item-side">
									{#if issue.requiresAdmin}
										<Badge variant="admin">{isAdmin ? 'Admin' : 'Admin required'}</Badge>
									{:else}
										<Badge variant="neutral">User</Badge>
									{/if}
								</div>
							</div>
						{/each}
					</div>
				</Card>
			{/each}
		</div>

		{#if selectedItems.length > 0}
			<div class="action-bar">
				<div class="ab-info">
					<span class="tabular">{selectedItems.length} selected</span>
					{#if needsAdminSelected && !isAdmin}
						<span class="ab-warn"><Icon name="shield" size={14} /> {selectedAdminCount} need admin</span>
					{/if}
				</div>
				<div class="ab-actions">
					<Button variant="ghost" size="sm" onclick={() => (selected = new Set())}>Clear</Button>
					<Button variant="primary" icon="registry" loading={fixing} onclick={requestFix}>
						Fix {selectedItems.length}
					</Button>
				</div>
			</div>
		{/if}
	{/if}
{:else}
	<Card padding="none">
		{#if backupsLoading && backups.length === 0}
			<div class="loading-row"><span class="spinner"></span> Loading backups…</div>
		{:else if backups.length === 0}
			<EmptyState
				icon="shield"
				title="No registry backups yet"
				description="A native backup is created automatically whenever the Registry Cleaner deletes entries. Backups can be restored here without external tools."
			/>
		{:else}
			<div class="backups">
				{#each backups as backup (backup.id)}
					<div class="backup-row">
						<span class="backup-icon"><Icon name="shield-check" size={18} /></span>
						<div class="backup-info">
							<div class="backup-title">{backup.description}</div>
							<div class="backup-meta">
								{formatDate(backup.createdAt)} · {backup.fileCount} backup file{backup.fileCount === 1 ? '' : 's'} · {formatBytes(backup.bytes)} · <span class="mono">{backup.id}</span>
							</div>
						</div>
						<span class="backup-time">{relativeTime(backup.createdAt)}</span>
						<Button variant="secondary" size="sm" icon="restore" onclick={() => askRestore(backup)}>Restore</Button>
					</div>
				{/each}
			</div>
		{/if}
	</Card>
{/if}

<Dialog
	open={confirmOpen}
	title="Delete selected registry entries?"
	message={`${pending.length} registry entr${pending.length === 1 ? 'y' : 'ies'} will be backed up and then deleted. You can restore the backup from the Backups tab.`}
	confirmLabel={`Delete ${pending.length}`}
	danger
	onCancel={() => (confirmOpen = false)}
	onConfirm={confirmFix}
/>

<Dialog
	open={restoreOpen}
	title="Restore this registry backup?"
	message={restoreTarget ? `The ${restoreTarget.fileCount} saved registry file(s) from ${formatDate(restoreTarget.createdAt)} will be imported back into Windows.` : ''}
	confirmLabel="Import backup"
	onCancel={() => (restoreOpen = false)}
	onConfirm={confirmRestore}
/>

<style>
	.tabs {
		margin-bottom: var(--space-4);
	}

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

	.groups {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
	}

	.group-head {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 13px 18px;
		border-bottom: 1px solid var(--hairline);
		flex-wrap: wrap;
	}

	.group-head h2 {
		font-size: var(--text-body);
		font-weight: 600;
	}

	.group-admin {
		margin-left: auto;
		font-size: var(--text-caption);
		color: var(--text-3);
	}

	.items {
		display: flex;
		flex-direction: column;
	}

	.item-row {
		display: flex;
		align-items: flex-start;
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

	.item-row > :global(label) {
		margin-top: 2px;
	}

	.item-info {
		flex: 1;
		min-width: 0;
	}

	.item-name {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.muted {
		color: var(--text-3);
		font-weight: 400;
	}

	.item-detail {
		font-size: var(--text-small);
		color: var(--text-2);
		margin-top: 2px;
	}

	.item-key {
		font-size: 11px;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		margin-top: 2px;
	}

	.item-side {
		flex-shrink: 0;
		margin-top: 1px;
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

	.ab-warn {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: var(--text-small);
		color: var(--warning);
		font-weight: 400;
	}

	.ab-actions {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.backups {
		display: flex;
		flex-direction: column;
	}

	.backup-row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 13px 18px;
		border-bottom: 1px solid var(--hairline);
	}

	.backup-row:last-child {
		border-bottom: none;
	}

	.backup-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 34px;
		height: 34px;
		border-radius: 10px;
		background: var(--success-soft);
		color: var(--success);
		flex-shrink: 0;
	}

	.backup-info {
		flex: 1;
		min-width: 0;
	}

	.backup-title {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.backup-meta {
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.backup-time {
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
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
