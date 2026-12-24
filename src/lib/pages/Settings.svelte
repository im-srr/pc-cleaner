<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Icon from '../ui/Icon.svelte';
	import SegmentedControl from '../ui/SegmentedControl.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import {
		adminStatus,
		checkUpdates,
		openDataFolder,
		openReleases,
		restartElevated,
	} from '../api';
	import { settings } from '../stores/settings.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes } from '../format';
	import type { PageId } from '../types';

	let { navigate: _navigate, onElevate }: { navigate: (page: PageId) => void; onElevate: () => void } = $props();

	let isAdmin = $state(false);
	let exclusionInput = $state('');
	let checking = $state(false);
	let updateMessage = $state('');

	onMount(() => {
		adminStatus()
			.then((v) => (isAdmin = v))
			.catch(() => {});
	});

	let effectiveProfile = $derived(
		settings.value.performanceProfile === 'auto'
			? (settings.profile?.detected ?? 'balanced')
			: settings.value.performanceProfile,
	);

	function addExclusion() {
		const value = exclusionInput.trim().replace(/\//g, '\\');
		if (!value) return;
		if (settings.value.excludedPaths.some((p) => p.toLowerCase() === value.toLowerCase())) {
			toasts.info('Folder is already excluded');
			return;
		}
		settings.update({ excludedPaths: [...settings.value.excludedPaths, value] });
		exclusionInput = '';
	}

	function removeExclusion(path: string) {
		settings.update({ excludedPaths: settings.value.excludedPaths.filter((p) => p !== path) });
	}

	async function checkForUpdates() {
		if (checking) return;
		checking = true;
		updateMessage = '';
		try {
			const info = await checkUpdates();
			if (info.updateAvailable && info.latest) {
				updateMessage = `v${info.latest} is available on GitHub Releases (you have v${info.current}).`;
				toasts.success(`Update available: v${info.latest}`, 'Download the new installer from GitHub Releases.', {
					actionLabel: 'View release',
					onAction: () => {
						openReleases().catch(() => {});
					},
				});
			} else {
				updateMessage = `You are up to date on v${info.current}.`;
			}
		} catch (e) {
			updateMessage = String(e);
		} finally {
			checking = false;
		}
	}

	async function openReleasesSafe() {
		try {
			await openReleases();
		} catch (e) {
			toasts.error('Could not open releases page', String(e));
		}
	}

	async function openData() {
		try {
			await openDataFolder();
		} catch (e) {
			toasts.error('Could not open data folder', String(e));
		}
	}

	async function elevate() {
		try {
			await restartElevated();
		} catch (e) {
			toasts.error('Could not restart as administrator', String(e));
		}
	}
</script>

<PageHeader title="Settings" subtitle="Appearance, performance profile, Purge Bin and data preferences. Everything is stored locally on this PC." />

<div class="settings">
	<Card>
		<div class="section-head">
			<div>
				<h2>Appearance</h2>
				<p>Theme and motion follow the Ink &amp; Azur design system.</p>
			</div>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Theme</span>
				<span class="hint">System follows your Windows app theme automatically.</span>
			</div>
			<SegmentedControl
				value={settings.value.theme}
				onChange={(v) => settings.update({ theme: v })}
				options={[
					{ value: 'system', label: 'System' },
					{ value: 'light', label: 'Light' },
					{ value: 'dark', label: 'Dark' },
				]}
			/>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Motion</span>
				<span class="hint">Reduce motion turns transitions into instant changes.</span>
			</div>
			<SegmentedControl
				value={settings.value.reducedMotion}
				onChange={(v) => settings.update({ reducedMotion: v })}
				options={[
					{ value: 'system', label: 'Follow Windows' },
					{ value: 'on', label: 'Reduce' },
					{ value: 'off', label: 'Full' },
				]}
			/>
		</div>
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>Performance profile</h2>
				<p>Profiles tune monitor refresh, motion and visual load for this machine. No feature is ever removed.</p>
			</div>
			<Badge variant="info">{effectiveProfile} active</Badge>
		</div>
		{#if settings.profile}
			<div class="detected">
				<Icon name="cpu" size={15} />
				<span>
					Detected: <strong class="tabular">{settings.profile.cores} cores</strong> ·
					<strong class="tabular">{formatBytes(settings.profile.ramBytes)} RAM</strong> ·
					<strong>{settings.profile.diskType.toUpperCase()}</strong> system disk
				</span>
			</div>
		{/if}
		<div class="setting-row">
			<div class="label">
				<span>Profile</span>
				<span class="hint">
					{#if effectiveProfile === 'low'}
						Low-end: calmer transitions and lower visual load. Scan concurrency limits arrive with the deeper scanners.
					{:else if effectiveProfile === 'full'}
						Full: richer transitions and faster refresh defaults.
					{:else}
						Balanced: moderate refresh rates and transitions.
					{/if}
				</span>
			</div>
			<SegmentedControl
				value={settings.value.performanceProfile}
				onChange={(v) => settings.update({ performanceProfile: v })}
				options={[
					{ value: 'auto', label: 'Auto' },
					{ value: 'low', label: 'Low-end' },
					{ value: 'balanced', label: 'Balanced' },
					{ value: 'full', label: 'Full' },
				]}
			/>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Monitor refresh interval</span>
				<span class="hint">How often CPU, memory and disk stats update while visible.</span>
			</div>
			<SegmentedControl
				value={String(settings.value.monitorIntervalMs)}
				onChange={(v) => settings.update({ monitorIntervalMs: Number(v) })}
				options={[
					{ value: '1000', label: '1 s' },
					{ value: '2000', label: '2 s' },
					{ value: '5000', label: '5 s' },
				]}
			/>
		</div>
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>Purge Bin</h2>
				<p>Cleaned items are kept in the Purge Bin until you empty it or this age limit passes.</p>
			</div>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Keep cleaned items for</span>
				<span class="hint">Older items are removed automatically when the app starts.</span>
			</div>
			<SegmentedControl
				value={String(settings.value.purgeBinRetentionDays)}
				onChange={(v) => settings.update({ purgeBinRetentionDays: Number(v) })}
				options={[
					{ value: '0', label: 'Keep all' },
					{ value: '7', label: '7 days' },
					{ value: '30', label: '30 days' },
					{ value: '90', label: '90 days' },
				]}
			/>
		</div>
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>Exclusions</h2>
				<p>Folders listed here are skipped by cleanup and leftover scans.</p>
			</div>
		</div>
		<div class="exclusion-add">
			<input
				type="text"
				placeholder="e.g. D:\Projects\important-data"
				bind:value={exclusionInput}
				onkeydown={(e) => {
					if (e.key === 'Enter') addExclusion();
				}}
				aria-label="Folder path to exclude"
			/>
			<Button variant="secondary" icon="plus" onclick={addExclusion}>Add folder</Button>
		</div>
		{#if settings.value.excludedPaths.length === 0}
			<div class="exclusions-empty">No excluded folders. Everything except protected system locations is eligible for scans.</div>
		{:else}
			<div class="exclusion-list">
				{#each settings.value.excludedPaths as path (path)}
					<span class="exclusion-chip">
						<Icon name="folder" size={14} />
						<span class="mono">{path}</span>
						<button type="button" aria-label={`Remove ${path}`} onclick={() => removeExclusion(path)}>
							<Icon name="x" size={13} />
						</button>
					</span>
				{/each}
			</div>
		{/if}
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>Administrator</h2>
				<p>PC Cleaner runs as a standard user. System-wide fixes ask for an elevated restart only when needed.</p>
			</div>
			{#if isAdmin}
				<Badge variant="safe" icon="shield-check">Administrator</Badge>
			{:else}
				<Badge variant="neutral" icon="shield">Standard user</Badge>
			{/if}
		</div>
		{#if !isAdmin}
			<div class="setting-row">
				<div class="label">
					<span>Restart with administrator rights</span>
					<span class="hint">Needed for HKLM registry fixes, Windows Update cache and system temp files.</span>
				</div>
				<Button variant="secondary" icon="shield" onclick={onElevate}>Restart as administrator</Button>
			</div>
		{/if}
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>About</h2>
				<p>PC Cleaner {__APP_VERSION__} · MIT License · <button type="button" class="link" onclick={openReleasesSafe}>View releases on GitHub</button></p>
			</div>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Data folder</span>
				<span class="hint">Settings, activity log, backups and Purge Bin manifest are stored locally.</span>
			</div>
			<Button variant="secondary" icon="folder" onclick={openData}>Open data folder</Button>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Notify me about new releases</span>
				<span class="hint">Saved for the signed in-app updater arriving in a later phase. Nothing is downloaded automatically.</span>
			</div>
			<Toggle
				checked={settings.value.checkUpdates}
				label="Notify me about new releases"
				onChange={(v) => settings.update({ checkUpdates: v })}
			/>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Updates</span>
				<span class="hint">
					{#if updateMessage}
						{updateMessage}
					{:else}
						New versions install per-user from GitHub Releases without losing settings or the Purge Bin.
					{/if}
				</span>
			</div>
			<div class="update-actions">
				<Button variant="soft" icon="download" loading={checking} onclick={checkForUpdates}>Check for updates</Button>
				<Button variant="ghost" icon="external" onclick={openReleasesSafe}>Releases</Button>
			</div>
		</div>
	</Card>
</div>

<style>
	.settings {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		max-width: 860px;
	}

	.settings :global(.card) {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.section-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-4);
		flex-wrap: wrap;
	}

	h2 {
		font-size: var(--text-lead);
		font-weight: 600;
	}

	.section-head p {
		margin-top: 3px;
		font-size: var(--text-small);
		color: var(--text-2);
		max-width: 66ch;
		line-height: 1.5;
	}

	.setting-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-6);
		padding-top: 14px;
		border-top: 1px solid var(--hairline);
		flex-wrap: wrap;
	}

	.label {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		flex: 1;
	}

	.label > span:first-child {
		font-size: var(--text-body-sm);
		font-weight: 500;
	}

	.hint {
		font-size: var(--text-small);
		color: var(--text-3);
		max-width: 52ch;
		line-height: 1.45;
		color: var(--text-3);
	}

	.detected {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 9px 11px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		font-size: var(--text-small);
		color: var(--text-2);
	}

	.detected :global(svg) {
		color: var(--accent);
	}

	.detected strong {
		color: var(--text);
		font-weight: 500;
	}

	.exclusion-add {
		display: flex;
		gap: 8px;
	}

	.exclusion-add input {
		flex: 1;
		height: 36px;
		padding: 0 12px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		color: var(--text);
		font-size: var(--text-body-sm);
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.exclusion-add input::placeholder {
		color: var(--text-3);
	}

	.exclusion-add input:focus {
		outline: none;
		border-color: var(--focus);
	}

	.exclusions-empty {
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.exclusion-list {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}

	.exclusion-chip {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: 5px 6px 5px 9px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-pill);
		font-size: var(--text-small);
		color: var(--text-2);
		max-width: 100%;
	}

	.exclusion-chip > span {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.exclusion-chip button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 20px;
		height: 20px;
		border-radius: 50%;
		color: var(--text-3);
		flex-shrink: 0;
	}

	.exclusion-chip button:hover {
		background: var(--surface-hover);
		color: var(--danger);
	}

	.link {
		color: var(--accent);
		font-size: inherit;
		font-weight: 500;
	}

	.update-actions {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.link:hover {
		color: var(--accent-strong);
		text-decoration: underline;
	}
</style>
