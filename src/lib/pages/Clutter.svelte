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
	import { analyzeFolder, deleteClutter, newJobId, scanClutter, scanDuplicates } from '../api';
	import { jobs } from '../stores/jobs.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes, formatDate } from '../format';
	import type { ClutterItem, DuplicateFile, DuplicateGroup, FolderAnalysis, PageId } from '../types';

	let { navigate: _navigate }: { navigate: (page: PageId) => void } = $props();

	type ItemKind = 'large' | 'dev' | 'installers' | 'empty';
	type Tab = ItemKind | 'duplicates' | 'space';

	const TABS: { value: Tab; label: string; icon: string }[] = [
		{ value: 'large', label: 'Large files', icon: 'file' },
		{ value: 'dev', label: 'Dev caches', icon: 'cpu' },
		{ value: 'installers', label: 'Old installers', icon: 'disk' },
		{ value: 'empty', label: 'Empty folders', icon: 'folder' },
		{ value: 'duplicates', label: 'Duplicates', icon: 'copy' },
		{ value: 'space', label: 'Space Lens', icon: 'chart' },
	];

	const LABELS: Record<Tab, string> = {
		large: 'Large files',
		dev: 'Dev caches',
		installers: 'Old installers',
		empty: 'Empty folders',
		duplicates: 'Duplicates',
		space: 'Space Lens',
	};

	function isItemKind(value: Tab): value is ItemKind {
		return value === 'large' || value === 'dev' || value === 'installers' || value === 'empty';
	}

	let kind = $state<Tab>('large');

	// --- Clutter scanner tabs (large files, dev caches, old installers, empty folders)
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

	// --- Duplicate finder
	let dupGroups = $state<DuplicateGroup[]>([]);
	let dupScanned = $state(false);
	let dupScanning = $state(false);
	let dupJobId = $state<string | null>(null);
	let dupSelected = $state<Set<string>>(new Set());
	let dupConfirmOpen = $state(false);
	let dupCleaning = $state(false);

	function keeperIndex(group: DuplicateGroup): number {
		let keep = 0;
		for (let i = 1; i < group.files.length; i++) {
			if (group.files[i].modified < group.files[keep].modified) keep = i;
		}
		return keep;
	}

	let dupSelectablePaths = $derived.by(() => {
		const paths: string[] = [];
		for (const group of dupGroups) {
			const keep = keeperIndex(group);
			group.files.forEach((file, index) => {
				if (index !== keep) paths.push(file.path);
			});
		}
		return paths;
	});

	let dupSelectedFiles = $derived.by(() => {
		const picked: DuplicateFile[] = [];
		for (const group of dupGroups) {
			for (const file of group.files) {
				if (dupSelected.has(file.path)) picked.push(file);
			}
		}
		return picked;
	});

	let dupSelectedBytes = $derived(dupSelectedFiles.reduce((s, f) => s + f.bytes, 0));
	let dupTotalReclaimable = $derived(dupGroups.reduce((s, g) => s + g.reclaimableBytes, 0));
	let dupAllSelected = $derived(
		dupSelectablePaths.length > 0 && dupSelectablePaths.every((p) => dupSelected.has(p)),
	);
	let dupSomeSelected = $derived(dupSelectedFiles.length > 0 && !dupAllSelected);

	// --- Space Lens
	let spacePathInput = $state('');
	let spaceAnalysis = $state<FolderAnalysis | null>(null);
	let spaceLoading = $state(false);
	let spaceError = $state('');
	let spaceHistory = $state<string[]>([]);

	let spaceChildren = $derived(
		spaceAnalysis
			? [...spaceAnalysis.children].sort(
					(a, b) => b.bytes - a.bytes || a.name.localeCompare(b.name),
				)
			: [],
	);
	let spaceMaxChild = $derived(spaceChildren.reduce((m, c) => Math.max(m, c.bytes), 0));
	let spaceCrumbs = $derived(buildCrumbs(spaceAnalysis?.path ?? ''));

	onMount(() => {
		startScan('large');
	});

	function switchKind(next: Tab) {
		kind = next;
		items = [];
		scannedKind = '';
		selected = new Set();
		if (next === 'duplicates') {
			if (!dupScanned && !dupScanning) void startDuplicateScan();
			return;
		}
		if (next === 'space') {
			if (!spaceAnalysis && !spaceLoading) void runAnalysis(null, 'none');
			return;
		}
		void startScan(next);
	}

	async function startScan(target: ItemKind = 'large') {
		if (scanning) return;
		scanning = true;
		selected = new Set();
		items = [];
		scannedKind = '';
		const job = newJobId();
		jobId = job;
		jobs.start(job, `Scanning: ${LABELS[target]}`);
		try {
			const result = await scanClutter(target, job);
			if (kind === target) {
				items = result.data;
				scannedKind = target;
			}
			if (result.cancelled) toasts.info('Scan cancelled', 'Showing partial results.');
		} catch (e) {
			toasts.error('Scan failed', String(e));
		} finally {
			jobs.finish(job);
			if (jobId === job) jobId = null;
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
			if (jobId === cleanJob) jobId = null;
			cleaning = false;
		}
	}

	async function startDuplicateScan() {
		if (dupScanning) return;
		dupScanning = true;
		dupScanned = false;
		dupGroups = [];
		dupSelected = new Set();
		const job = newJobId();
		dupJobId = job;
		jobs.start(job, 'Scanning for duplicate files');
		try {
			const result = await scanDuplicates(job);
			dupGroups = result.data;
			dupScanned = true;
			const defaults = new Set<string>();
			for (const group of result.data) {
				const keep = keeperIndex(group);
				group.files.forEach((file, index) => {
					if (index !== keep) defaults.add(file.path);
				});
			}
			dupSelected = defaults;
			if (result.cancelled) toasts.info('Scan cancelled', 'Showing partial results.');
		} catch (e) {
			toasts.error('Duplicate scan failed', String(e));
		} finally {
			jobs.finish(job);
			if (dupJobId === job) dupJobId = null;
			dupScanning = false;
		}
	}

	function toggleDup(path: string) {
		const next = new Set(dupSelected);
		if (next.has(path)) next.delete(path);
		else next.add(path);
		dupSelected = next;
	}

	function toggleAllDup(checked: boolean) {
		dupSelected = checked ? new Set(dupSelectablePaths) : new Set();
	}

	async function confirmDupDelete() {
		dupConfirmOpen = false;
		if (dupCleaning || dupSelectedFiles.length === 0) return;
		dupCleaning = true;
		const chosen = [...dupSelectedFiles];
		const cleanJob = newJobId();
		dupJobId = cleanJob;
		jobs.start(cleanJob, 'Moving duplicates to Purge Bin');
		try {
			const report = await deleteClutter(
				chosen.map((file) => ({
					path: file.path,
					isDir: false,
					bytes: file.bytes,
					category: 'duplicate',
				})),
				cleanJob,
			);
			const failedPaths = new Set<string>();
			for (const error of report.errors) {
				const sep = error.indexOf(': ');
				if (sep > 0) failedPaths.add(error.slice(0, sep));
			}
			const removed = new Set(chosen.map((f) => f.path).filter((p) => !failedPaths.has(p)));
			dupGroups = dupGroups
				.map((group) => {
					const files = group.files.filter((f) => !removed.has(f.path));
					return {
						...group,
						files,
						totalBytes: group.size * files.length,
						reclaimableBytes: group.size * Math.max(0, files.length - 1),
					};
				})
				.filter((group) => group.files.length > 1);
			const remaining = new Set(dupGroups.flatMap((g) => g.files.map((f) => f.path)));
			dupSelected = new Set([...dupSelected].filter((p) => remaining.has(p)));
			if (report.deletedCount > 0) {
				toasts.success(
					`Moved ${report.deletedCount} duplicate${report.deletedCount === 1 ? '' : 's'} to Purge Bin`,
					`${formatBytes(report.freedBytes)} freed${report.failedCount ? ` · ${report.failedCount} skipped` : ''}`,
					{ actionLabel: 'Open Purge Bin', onAction: () => _navigate('purgebin') },
				);
				if (report.failedCount > 0) {
					toasts.warning('Some duplicates were skipped', report.errors[0]);
				}
			} else {
				toasts.warning(
					'No duplicates were moved',
					report.errors[0] ?? 'The files may already be gone.',
				);
			}
		} catch (e) {
			toasts.error('Could not move duplicates', String(e));
		} finally {
			jobs.finish(cleanJob);
			if (dupJobId === cleanJob) dupJobId = null;
			dupCleaning = false;
		}
	}

	function buildCrumbs(path: string): { label: string; path: string }[] {
		if (!path) return [];
		const parts = path.split(/[\\/]+/).filter((part) => part.length > 0);
		const crumbs: { label: string; path: string }[] = [];
		for (let i = 0; i < parts.length; i++) {
			let target = parts.slice(0, i + 1).join('\\');
			if (/^[A-Za-z]:$/.test(target)) target += '\\';
			crumbs.push({ label: parts[i], path: target });
		}
		return crumbs;
	}

	async function runAnalysis(path: string | null, historyMode: 'none' | 'push' | 'pop') {
		if (spaceLoading) return;
		if (historyMode === 'pop' && spaceHistory.length === 0) return;
		spaceLoading = true;
		spaceError = '';
		const previous = spaceAnalysis?.path ?? null;
		const requestPath =
			historyMode === 'pop' ? spaceHistory[spaceHistory.length - 1] : path;
		try {
			const analysis = await analyzeFolder(requestPath);
			if (historyMode === 'push' && previous && previous !== analysis.path) {
				spaceHistory = [...spaceHistory, previous];
			} else if (historyMode === 'pop') {
				spaceHistory = spaceHistory.slice(0, -1);
			}
			spaceAnalysis = analysis;
			spacePathInput = analysis.path;
		} catch (e) {
			spaceError = String(e);
			toasts.error('Could not analyze folder', String(e));
		} finally {
			spaceLoading = false;
		}
	}

	function openCrumb(path: string) {
		if (spaceAnalysis && path.toLowerCase() === spaceAnalysis.path.toLowerCase()) return;
		void runAnalysis(path, 'push');
	}

	function barWidth(bytes: number): number {
		if (!spaceMaxChild || spaceMaxChild <= 0 || bytes <= 0) return 0;
		return Math.min(100, Math.max(2, (bytes / spaceMaxChild) * 100));
	}

	function headerBusy(): boolean {
		if (kind === 'space') return spaceLoading;
		if (kind === 'duplicates') return dupScanning;
		return scanning;
	}

	function headerLoading(): boolean {
		if (kind === 'space') return spaceLoading;
		if (kind === 'duplicates') return dupScanning && !dupJobId;
		return scanning && !jobId;
	}

	function headerLabel(): string {
		if (kind === 'space') return 'Refresh';
		if (headerBusy()) return 'Cancel scan';
		return 'Scan again';
	}

	function headerAction() {
		if (kind === 'space') {
			void runAnalysis(spacePathInput.trim() || null, 'push');
			return;
		}
		if (kind === 'duplicates') {
			if (dupScanning) {
				if (dupJobId) jobs.cancel(dupJobId);
			} else {
				void startDuplicateScan();
			}
			return;
		}
		if (scanning) {
			if (jobId) jobs.cancel(jobId);
		} else if (isItemKind(kind)) {
			void startScan(kind);
		}
	}
</script>

<PageHeader
	title="Clutter"
	subtitle="Large files, developer caches, duplicate copies and forgotten installers that quietly consume disk space. Everything moves to the Purge Bin first."
>
	<Button
		variant="secondary"
		icon={headerBusy() && kind !== 'space' ? 'stop' : 'refresh'}
		loading={headerLoading()}
		onclick={headerAction}
	>
		{headerLabel()}
	</Button>
</PageHeader>

<div class="tabs">
	<SegmentedControl value={kind} onChange={switchKind} size="sm" options={TABS} />
</div>

{#if isItemKind(kind)}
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
{:else if kind === 'duplicates'}
	{#if dupScanning || dupJobId}
		<JobProgress jobId={dupJobId} fallbackPhase="Scanning for duplicate files" />
	{/if}

	{#if dupScanned && dupGroups.length > 0}
		<div class="toolbar">
			<div class="toolbar-left">
				<Checkbox
					checked={dupAllSelected}
					indeterminate={dupSomeSelected}
					onChange={toggleAllDup}
					label="Select all duplicate copies except the oldest in each group"
				/>
				<span class="count">
					{dupGroups.length} group{dupGroups.length === 1 ? '' : 's'} · {formatBytes(dupTotalReclaimable)} reclaimable
				</span>
			</div>
			<span class="note">Min 1 MB · matched by size, first 64 KB, then full hash · oldest copy in each group is kept</span>
		</div>
		<div class="dup-groups">
			{#each dupGroups as group (group.id)}
				<Card padding="none">
					<div class="dup-head">
						<span class="icon"><Icon name="copy" size={17} /></span>
						<div class="info">
							<div class="title-line">
								<span class="name">{group.files.length} copies · {formatBytes(group.size)} each</span>
								<Badge variant="caution">{formatBytes(group.reclaimableBytes)} reclaimable</Badge>
							</div>
							<div class="detail">Identical files found in your user profile</div>
						</div>
					</div>
					<div class="list">
						{#each group.files as file, index (file.path)}
							<div class={`row${index !== keeperIndex(group) && dupSelected.has(file.path) ? ' selected' : ''}`}>
								{#if index === keeperIndex(group)}
									<span class="keeper-slot" aria-hidden="true"></span>
								{:else}
									<Checkbox
										checked={dupSelected.has(file.path)}
										onChange={() => toggleDup(file.path)}
										label={`Select duplicate ${file.name}`}
									/>
								{/if}
								<span class="icon"><Icon name="file" size={17} /></span>
								<div class="info">
									<div class="title-line">
										<span class="name">{file.name}</span>
										{#if index === keeperIndex(group)}
											<Badge variant="safe">Keep · oldest</Badge>
										{:else}
											<Badge variant="neutral">Copy</Badge>
										{/if}
									</div>
									<div class="path mono" title={file.path}>{file.path}</div>
									{#if file.modified > 0}
										<div class="detail">Modified {formatDate(file.modified)}</div>
									{/if}
								</div>
								<span class="size tabular">{formatBytes(file.bytes)}</span>
							</div>
						{/each}
					</div>
				</Card>
			{/each}
		</div>
	{:else if dupScanned && !dupScanning}
		<Card>
			<EmptyState
				icon="shield-check"
				title="No duplicate files found"
				description="No identical copies of files 1 MB or larger were found in your user profile folders."
			/>
		</Card>
	{:else if !dupScanning}
		<Card>
			<EmptyState
				icon="copy"
				title="Find duplicate files"
				description="Scans your user profile for identical files 1 MB or larger. All copies except the oldest one in each group are pre-selected."
			>
				<Button variant="primary" icon="search" onclick={startDuplicateScan}>Scan for duplicates</Button>
			</EmptyState>
		</Card>
	{/if}

	{#if dupSelectedFiles.length > 0}
		<div class="action-bar">
			<div class="ab-info">
				<span class="tabular">
					{dupSelectedFiles.length} duplicate{dupSelectedFiles.length === 1 ? '' : 's'} selected
				</span>
				<span class="ab-bytes tabular">{formatBytes(dupSelectedBytes)}</span>
			</div>
			<div class="ab-actions">
				<Button variant="ghost" size="sm" onclick={() => (dupSelected = new Set())}>Clear</Button>
				<Button variant="primary" icon="cleanup" loading={dupCleaning} onclick={() => (dupConfirmOpen = true)}>
					Move {dupSelectedFiles.length} duplicate{dupSelectedFiles.length === 1 ? '' : 's'} to Purge Bin
				</Button>
			</div>
		</div>
	{/if}
{:else}
	<div class="space-controls">
		<form
			class="path-form"
			onsubmit={(e) => {
				e.preventDefault();
				void runAnalysis(spacePathInput.trim() || null, 'push');
			}}
		>
			<span class="path-icon"><Icon name="folder" size={16} /></span>
			<input
				class="path-input mono"
				type="text"
				bind:value={spacePathInput}
				placeholder="Folder path (defaults to your user profile)"
				aria-label="Folder to analyze"
				spellcheck="false"
			/>
			<Button type="submit" variant="primary" icon="search" loading={spaceLoading}>Analyze</Button>
		</form>
	</div>

	{#if spaceError}
		<div class="space-error">
			<Icon name="alert" size={15} />
			<span>{spaceError}</span>
		</div>
	{/if}

	{#if spaceAnalysis}
		<div class="crumbs-row">
			<Button
				variant="ghost"
				size="sm"
				icon="chevron-left"
				disabled={spaceHistory.length === 0 || spaceLoading}
				onclick={() => runAnalysis(null, 'pop')}
			>
				Back
			</Button>
			<nav class="crumbs" aria-label="Folder path">
				{#each spaceCrumbs as crumb, index (crumb.path)}
					<button
						type="button"
						class="crumb"
						title={crumb.path}
						onclick={() => openCrumb(crumb.path)}
					>
						{#if index > 0}<Icon name="chevron-right" size={12} />{/if}
						<span>{crumb.label}</span>
					</button>
				{/each}
			</nav>
			<span class="space-total tabular">
				{formatBytes(spaceAnalysis.totalBytes)} · {spaceAnalysis.fileCount} file{spaceAnalysis.fileCount === 1 ? '' : 's'}
			</span>
		</div>

		<Card padding="none">
			{#if spaceChildren.length === 0}
				<EmptyState
					compact
					icon="folder"
					title="This folder is empty"
					description="No files or subfolders were found here."
				/>
			{:else}
				<div class="space-list">
					{#each spaceChildren as child (child.path)}
						<button
							type="button"
							class={`space-row${child.isDir ? ' clickable' : ''}`}
							disabled={!child.isDir}
							title={child.isDir ? `Open ${child.path}` : child.path}
							onclick={() => {
								if (child.isDir) void runAnalysis(child.path, 'push');
							}}
						>
							<span class="icon"><Icon name={child.isDir ? 'folder' : 'file'} size={17} /></span>
							<span class="space-info">
								<span class="space-name-line">
									<span class="name">{child.name}</span>
									{#if child.isDir}
										<span class="space-meta">{child.fileCount} file{child.fileCount === 1 ? '' : 's'}</span>
									{/if}
								</span>
								<span class="bar-track" aria-hidden="true">
									<span class="bar-fill" style={`width:${barWidth(child.bytes)}%`}></span>
								</span>
							</span>
							<span class="size tabular">{formatBytes(child.bytes)}</span>
							{#if child.isDir}
								<span class="chev"><Icon name="chevron-right" size={15} /></span>
							{/if}
						</button>
					{/each}
				</div>
			{/if}
		</Card>
	{:else if spaceLoading}
		<Card>
			<EmptyState
				compact
				icon="chart"
				title="Analyzing folder…"
				description="Measuring the immediate children of this folder. Folders are measured recursively without following links."
			/>
		</Card>
	{/if}
{/if}

<Dialog
	open={confirmOpen}
	title="Move selected clutter to the Purge Bin?"
	message={`${selectedItems.length} item${selectedItems.length === 1 ? '' : 's'} (${formatBytes(selectedBytes)}) will be moved to the Purge Bin. You can restore them until the bin is emptied.`}
	confirmLabel="Move to Purge Bin"
	onCancel={() => (confirmOpen = false)}
	onConfirm={confirmDelete}
/>

<Dialog
	open={dupConfirmOpen}
	title="Move selected duplicates to the Purge Bin?"
	message={`${dupSelectedFiles.length} duplicate${dupSelectedFiles.length === 1 ? '' : 's'} (${formatBytes(dupSelectedBytes)}) will be moved to the Purge Bin. The oldest copy of each group stays in place, and you can restore files until the bin is emptied.`}
	confirmLabel="Move to Purge Bin"
	onCancel={() => (dupConfirmOpen = false)}
	onConfirm={confirmDupDelete}
/>

<style>
	.tabs { margin-bottom: var(--space-4); overflow-x: auto; }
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

	.dup-groups { display: flex; flex-direction: column; gap: var(--space-3); }
	.dup-head { display: flex; align-items: center; gap: 12px; padding: 12px 18px; border-bottom: 1px solid var(--hairline); background: var(--surface-2); }
	.keeper-slot { width: 18px; height: 18px; flex-shrink: 0; }

	.space-controls { margin-bottom: var(--space-3); }
	.path-form { display: flex; align-items: center; gap: 8px; }
	.path-icon { display: inline-flex; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 10px; background: var(--surface-2); color: var(--accent); flex-shrink: 0; }
	.path-input { flex: 1; min-width: 0; height: 34px; padding: 0 12px; background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-md); color: var(--text); font-size: var(--text-body-sm); }
	.path-input::placeholder { color: var(--text-3); }
	.path-input:focus { border-color: var(--focus); background: var(--surface-1); }

	.space-error { display: flex; align-items: center; gap: 8px; margin-bottom: var(--space-3); padding: 10px 12px; border: 1px solid var(--danger); border-radius: var(--radius-md); background: var(--danger-soft); color: var(--danger); font-size: var(--text-small); word-break: break-word; }

	.crumbs-row { display: flex; align-items: center; gap: 8px; margin-bottom: var(--space-3); flex-wrap: wrap; }
	.crumbs { display: flex; align-items: center; gap: 2px; flex: 1; min-width: 0; overflow-x: auto; white-space: nowrap; }
	.crumb { display: inline-flex; align-items: center; gap: 2px; padding: 4px 6px; border-radius: var(--radius-sm); color: var(--text-2); font-size: var(--text-small); }
	.crumb:hover { background: var(--surface-hover); color: var(--text); }
	.space-total { font-size: var(--text-small); color: var(--text-2); white-space: nowrap; }

	.space-list { display: flex; flex-direction: column; }
	.space-row { display: flex; align-items: center; gap: 12px; width: 100%; padding: 10px 18px; border-bottom: 1px solid var(--hairline); text-align: left; transition: background-color var(--dur-fast) var(--ease-out); }
	.space-row:last-child { border-bottom: none; }
	.space-row:disabled { opacity: 1; cursor: default; }
	.space-row.clickable:hover { background: var(--surface-hover); }
	.space-info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 6px; }
	.space-name-line { display: flex; align-items: center; gap: 8px; min-width: 0; }
	.space-name-line .name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.space-meta { font-size: var(--text-small); color: var(--text-3); white-space: nowrap; }
	.bar-track { display: block; width: 100%; height: 6px; border-radius: 999px; background: var(--surface-2); overflow: hidden; }
	.bar-fill { display: block; height: 100%; border-radius: 999px; background: var(--accent); }
	.chev { display: inline-flex; align-items: center; color: var(--text-3); flex-shrink: 0; }

	.action-bar { position: sticky; bottom: var(--space-4); z-index: 20; display: flex; align-items: center; justify-content: space-between; gap: var(--space-4); margin-top: var(--space-4); padding: 10px 12px 10px 16px; background: var(--surface-2); border: 1px solid var(--hairline-strong); border-radius: var(--radius-lg); box-shadow: var(--shadow-2); animation: barUp var(--dur-base) var(--ease-out); }
	.ab-info { display: flex; align-items: center; gap: 10px; font-size: var(--text-body-sm); font-weight: 500; }
	.ab-bytes { color: var(--text-3); font-weight: 400; }
	.ab-actions { display: flex; align-items: center; gap: 8px; }
	@keyframes barUp { from { opacity: 0; transform: translateY(8px); } }
</style>
