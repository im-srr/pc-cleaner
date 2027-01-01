<script lang="ts">
	import { onMount } from 'svelte';
	import { check as checkSignedUpdate, type Update } from '@tauri-apps/plugin-updater';
	import { relaunch } from '@tauri-apps/plugin-process';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Icon from '../ui/Icon.svelte';
	import SegmentedControl from '../ui/SegmentedControl.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import ProgressBar from '../ui/ProgressBar.svelte';
	import {
		adminStatus,
		checkUpdates,
		exportSettings,
		importSettings,
		openDataFolder,
		openReleases,
		probeUpdateAsset,
		restartElevated,
	} from '../api';
	import { settings } from '../stores/settings.svelte';
	import { toasts } from '../stores/toasts.svelte';
	import { formatBytes } from '../format';
	import type { AppSettings, PageId } from '../types';

	interface PendingUpdateInfo {
		version: string;
		currentVersion: string;
		body: string;
		date: string | null;
		size: number | null;
	}

	const METRIC_TOGGLES: { key: keyof AppSettings['taskbarMetrics']; label: string; icon: string }[] = [
		{ key: 'showNetwork', label: 'Network', icon: 'network' },
		{ key: 'showCpu', label: 'CPU', icon: 'cpu' },
		{ key: 'showGpu', label: 'GPU', icon: 'gpu' },
		{ key: 'showMem', label: 'Memory', icon: 'memory' },
		{ key: 'showDisk', label: 'Disk', icon: 'disk' },
	];

	const LAST_EXPORT_KEY = 'revive-pc-cleaner.lastExportPath';

	let {
		navigate: _navigate,
		onElevate,
		autoUpdateCheck = false,
		onAutoCheckHandled = () => {},
	}: {
		navigate: (page: PageId) => void;
		onElevate: () => void;
		autoUpdateCheck?: boolean;
		onAutoCheckHandled?: () => void;
	} = $props();

	$effect(() => {
		if (autoUpdateCheck) {
			onAutoCheckHandled();
			checkForUpdates();
		}
	});

	let isAdmin = $state(false);
	let exclusionInput = $state('');
	let checking = $state(false);
	let updateMessage = $state('');

	// Signed updater flow (Tauri updater + process plugins).
	let updateDialogOpen = $state(false);
	let pendingUpdate = $state.raw<Update | null>(null);
	let pendingInfo = $state.raw<PendingUpdateInfo | null>(null);
	let updateBusy = $state<'idle' | 'downloading' | 'installing'>('idle');
	let downloadedBytes = $state(0);
	let downloadTotal = $state<number | null>(null);

	// Settings backup (export/import).
	let exporting = $state(false);
	let importing = $state(false);
	let exportPath = $state('');
	let importPath = $state('');
	let importConfirmOpen = $state(false);

	let updateProgressPct = $derived(
		downloadTotal && downloadTotal > 0
			? Math.min(100, (downloadedBytes / downloadTotal) * 100)
			: null,
	);

	onMount(() => {
		adminStatus()
			.then((v) => (isAdmin = v))
			.catch(() => {});
		try {
			const saved = localStorage.getItem(LAST_EXPORT_KEY);
			if (saved) {
				exportPath = saved;
				importPath = saved;
			}
		} catch {
			// localStorage can be unavailable; export still works.
		}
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

	function toggleTaskbarMetric(key: keyof AppSettings['taskbarMetrics'], value: boolean) {
		settings.update({
			taskbarMetrics: { ...settings.value.taskbarMetrics, [key]: value },
		});
	}

	function extractAssetUrl(raw: Record<string, unknown>): string | null {
		const platforms = raw.platforms;
		if (!platforms || typeof platforms !== 'object') return null;
		const entries = platforms as Record<string, unknown>;
		const preferred = entries['windows-x86_64'];
		const candidates = [preferred, ...Object.entries(entries).filter(([key]) => key.startsWith('windows')).map(([, value]) => value)];
		for (const candidate of candidates) {
			if (candidate && typeof candidate === 'object') {
				const url = (candidate as Record<string, unknown>).url;
				if (typeof url === 'string' && url.length > 0) return url;
			}
		}
		return null;
	}

	async function closePendingUpdate() {
		const current = pendingUpdate;
		pendingUpdate = null;
		pendingInfo = null;
		if (current) {
			try {
				await current.close();
			} catch {
				// Resource may already be released on the Rust side.
			}
		}
	}

	async function checkForUpdates() {
		if (checking) return;
		checking = true;
		updateMessage = '';
		try {
			const update = await checkSignedUpdate({ timeout: 15000 });
			if (update) {
				let size: number | null = null;
				const assetUrl = extractAssetUrl(update.rawJson ?? {});
				if (assetUrl) {
					try {
						size = await probeUpdateAsset(assetUrl);
					} catch {
						size = null;
					}
				}
				await closePendingUpdate();
				pendingUpdate = update;
				pendingInfo = {
					version: update.version,
					currentVersion: update.currentVersion,
					body: update.body ?? '',
					date: update.date ?? null,
					size,
				};
				updateBusy = 'idle';
				downloadedBytes = 0;
				downloadTotal = size;
				updateDialogOpen = true;
				updateMessage = `v${update.version} is available (you have v${update.currentVersion}).`;
			} else {
				await closePendingUpdate();
				updateMessage = `You are up to date on v${__APP_VERSION__}.`;
				toasts.info('You are up to date', `v${__APP_VERSION__} is the latest version.`);
			}
		} catch (pluginError) {
			// The signed updater endpoint can be unavailable before a signed release
			// exists or while offline; fall back to the native WinHTTP release check.
			await fallbackUpdateCheck(pluginError);
		} finally {
			checking = false;
		}
	}

	async function fallbackUpdateCheck(pluginError: unknown) {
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
		} catch (nativeError) {
			updateMessage = 'Could not check for updates right now. Use Releases to check on GitHub.';
			toasts.error(
				'Could not check for updates',
				`${String(nativeError)}${pluginError ? ` (${String(pluginError)})` : ''}`,
			);
		}
	}

	async function installUpdate() {
		const update = pendingUpdate;
		if (!update || updateBusy !== 'idle') return;
		updateBusy = 'downloading';
		downloadedBytes = 0;
		downloadTotal = pendingInfo?.size ?? null;
		try {
			await update.downloadAndInstall((event) => {
				if (event.event === 'Started') {
					downloadedBytes = 0;
					if (event.data.contentLength && event.data.contentLength > 0) {
						downloadTotal = event.data.contentLength;
						if (pendingInfo) {
							pendingInfo = { ...pendingInfo, size: event.data.contentLength };
						}
					}
					updateBusy = 'downloading';
				} else if (event.event === 'Progress') {
					downloadedBytes += event.data.chunkLength;
				} else if (event.event === 'Finished') {
					updateBusy = 'installing';
				}
			});
			updateBusy = 'installing';
			updateMessage = `Update v${update.version} downloaded and verified. Installing…`;
			try {
				await relaunch();
			} catch (relaunchError) {
				// On Windows the installer normally restarts the app itself.
				console.warn('Relaunch after update failed', relaunchError);
				updateMessage = `Update v${update.version} installed. Restart Revive PC Cleaner to finish.`;
			}
		} catch (e) {
			updateBusy = 'idle';
			updateDialogOpen = false;
			updateMessage = `Update failed: ${String(e)}`;
			toasts.error('Could not install update', String(e));
			await closePendingUpdate();
		}
	}

	async function laterUpdate() {
		if (updateBusy !== 'idle') return;
		updateDialogOpen = false;
		updateMessage = `Update dismissed. You can check again at any time.`;
		await closePendingUpdate();
	}

	async function exportNow() {
		if (exporting) return;
		exporting = true;
		try {
			const path = await exportSettings();
			exportPath = path;
			importPath = path;
			try {
				localStorage.setItem(LAST_EXPORT_KEY, path);
			} catch {
				// Ignore storage failures; the path is still shown in the field.
			}
			toasts.success('Settings exported', path);
		} catch (e) {
			toasts.error('Could not export settings', String(e));
		} finally {
			exporting = false;
		}
	}

	function requestImport() {
		if (!importPath.trim()) {
			toasts.info(
				'Choose an export first',
				'Export your settings or paste the path of a settings JSON file in the Revive PC Cleaner exports folder.',
			);
			return;
		}
		importConfirmOpen = true;
	}

	async function confirmImport() {
		importConfirmOpen = false;
		const path = importPath.trim();
		if (!path || importing) return;
		importing = true;
		try {
			const saved = await importSettings(path);
			await settings.adopt(saved);
			toasts.success('Settings imported', 'Your exported settings are now active.');
		} catch (e) {
			toasts.error('Could not import settings', String(e));
		} finally {
			importing = false;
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
				<h2>Taskbar monitor</h2>
				<p>
					A lightweight native overlay docked to the taskbar, drawn by the Rust backend — not a second WebView
					and no helper processes. It shows upload/download rate, CPU, GPU, memory and disk in sharp spread
					text, fixed columns with transparent background and no shifting as numbers change; it keeps running
					in the system tray after you close the main window.
				</p>
			</div>
			{#if settings.value.taskbarEnabled}
				<Badge variant="info" icon="performance">Active</Badge>
			{:else}
				<Badge variant="neutral">Off</Badge>
			{/if}
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Show taskbar monitor</span>
				<span class="hint">
					Off by default. Transparent, fixed-column native text docked beside the system tray. When enabled,
					closing the main window minimizes Revive PC Cleaner to the tray and keeps the monitor running in the
					background. Right-click the monitor panel (or the tray icon) for Check for updates, Help, About and
					Exit.
				</span>
			</div>
			<Toggle
				checked={settings.value.taskbarEnabled}
				label="Show taskbar monitor"
				onChange={(v) => settings.update({ taskbarEnabled: v })}
			/>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Refresh interval</span>
				<span class="hint">How often the overlay samples CPU, memory, disk, GPU and network.</span>
			</div>
			<SegmentedControl
				value={String(settings.value.taskbarIntervalMs)}
				onChange={(v) => settings.update({ taskbarIntervalMs: Number(v) })}
				options={[
					{ value: '1000', label: '1 s' },
					{ value: '2000', label: '2 s' },
					{ value: '5000', label: '5 s' },
				]}
			/>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Metrics</span>
				<span class="hint">
					Pick which metrics appear in the two rows. Missing sensors, such as GPU on older Windows builds, show
					as --. With every metric off the overlay stays hidden.
				</span>
			</div>
			<div class="metric-toggles">
				{#each METRIC_TOGGLES as metric (metric.key)}
					<div class="metric">
						<span class="metric-label"><Icon name={metric.icon} size={14} />{metric.label}</span>
						<Toggle
							checked={settings.value.taskbarMetrics[metric.key]}
							label={`Show ${metric.label}`}
							onChange={(v) => toggleTaskbarMetric(metric.key, v)}
						/>
					</div>
				{/each}
			</div>
		</div>
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>Windows startup</h2>
				<p>Choose whether Revive PC Cleaner opens automatically when you sign in to Windows.</p>
			</div>
			{#if settings.value.launchAtStartup}
				<Badge variant="info">Enabled</Badge>
			{:else}
				<Badge variant="neutral">Off</Badge>
			{/if}
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Open in start-up</span>
				<span class="hint">
					Adds Revive PC Cleaner to your per-user Windows startup list (HKCU Run, no administrator rights needed).
					If the taskbar monitor is enabled, it starts quietly in the system tray. Turning this off removes the
					startup entry.
				</span>
			</div>
			<Toggle
				checked={settings.value.launchAtStartup}
				label="Open in start-up"
				onChange={(v) => settings.update({ launchAtStartup: v })}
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
				<span class="hint">Older items can be removed from the Purge Bin page with Remove expired. Nothing is deleted at startup.</span>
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
				<h2>Settings backup</h2>
				<p>
					Export your preferences to a timestamped JSON file under <span class="mono">%APPDATA%\Revive PC Cleaner\exports</span>
					and import them back later. Exports stay on this PC and import paths are validated before use.
				</p>
			</div>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Export settings</span>
				<span class="hint">Saves theme, profile, taskbar monitor, startup setting, exclusions, unused-app threshold and Purge Bin retention to a new snapshot file.</span>
			</div>
			<Button variant="soft" icon="download" loading={exporting} onclick={exportNow}>Export settings</Button>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Import settings</span>
				<span class="hint">
					{#if exportPath}
						Latest export: <span class="mono">{exportPath}</span>. Importing replaces the current settings after confirmation.
					{:else}
						Export first or paste the path of a settings file from the exports folder. Importing replaces the current settings after confirmation.
					{/if}
				</span>
			</div>
			<div class="backup-import">
				<input
					type="text"
					class="backup-input mono"
					bind:value={importPath}
					placeholder="...\Revive PC Cleaner\exports\settings-YYYYMMDD-HHMMSS.json"
					aria-label="Settings export file path"
					spellcheck="false"
					onkeydown={(e) => {
						if (e.key === 'Enter') requestImport();
					}}
				/>
				<Button variant="secondary" icon="upload" loading={importing} onclick={requestImport}>Import settings</Button>
			</div>
		</div>
	</Card>

	<Card>
		<div class="section-head">
			<div>
				<h2>Administrator</h2>
				<p>Normal launches request administrator rights. The quiet sign-in startup stays non-elevated so your taskbar monitor can start without a UAC prompt.</p>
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
				<p>Revive PC Cleaner {__APP_VERSION__} · MIT License · <button type="button" class="link" onclick={openReleasesSafe}>View releases on GitHub</button></p>
			</div>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Data folder</span>
				<span class="hint">Settings, activity log, backups, exports and Purge Bin manifest are stored locally.</span>
			</div>
			<Button variant="secondary" icon="folder" onclick={openData}>Open data folder</Button>
		</div>
		<div class="setting-row">
			<div class="label">
				<span>Updates</span>
				<span class="hint">
					{#if updateMessage}
						{updateMessage}
					{:else}
						No background network checks run automatically. Updates are signed and verified before installation.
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

<Dialog
	open={updateDialogOpen && pendingInfo !== null}
	title={pendingInfo ? `Update to Revive PC Cleaner v${pendingInfo.version}?` : 'Update available'}
	confirmLabel="Download & install"
	cancelLabel="Later"
	onCancel={() => {
		if (updateBusy === 'idle') void laterUpdate();
	}}
	onConfirm={() => {
		if (updateBusy === 'idle') void installUpdate();
	}}
>
	{#if pendingInfo}
		<div class="update-dialog">
			<p class="update-lead">
				You have v{pendingInfo.currentVersion}. The signed installer is downloaded from GitHub Releases, verified
				with the app's public key, and installed per-user.
			</p>
			<ul class="update-facts">
				<li><span>Version</span><strong class="tabular">v{pendingInfo.version}</strong></li>
				<li>
					<span>Size</span>
					<strong class="tabular">
						{#if pendingInfo.size}{formatBytes(pendingInfo.size)}{:else if downloadTotal}{formatBytes(downloadTotal)}{:else}Shown when the download starts{/if}
					</strong>
				</li>
				{#if pendingInfo.date}
					<li><span>Published</span><strong>{pendingInfo.date.slice(0, 10)}</strong></li>
				{/if}
			</ul>
			{#if pendingInfo.body}
				<div class="update-notes">
					<span class="update-notes-label">Release notes</span>
					<p>{pendingInfo.body}</p>
				</div>
			{/if}
			{#if updateBusy !== 'idle'}
				<div class="update-progress">
					<div class="update-progress-head">
						<span>{updateBusy === 'installing' ? 'Installing update…' : 'Downloading update…'}</span>
						<span class="tabular">
							{#if downloadTotal}
								{formatBytes(downloadedBytes)} / {formatBytes(downloadTotal)}
							{:else}
								{formatBytes(downloadedBytes)}
							{/if}
						</span>
					</div>
					<ProgressBar value={updateProgressPct} height={6} label="Update download progress" />
				</div>
			{/if}
		</div>
	{/if}
</Dialog>

<Dialog
	open={importConfirmOpen}
	title="Import settings from this export?"
	message={`Current settings will be replaced by the values in ${importPath.trim() || 'the selected export'}. Only validated .json files inside the Revive PC Cleaner exports folder can be imported.`}
	confirmLabel="Import settings"
	danger
	onCancel={() => (importConfirmOpen = false)}
	onConfirm={confirmImport}
/>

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

	.metric-toggles {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
		justify-content: flex-end;
		max-width: 380px;
	}

	.metric {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		padding: 5px 8px 5px 10px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		font-size: var(--text-small);
		color: var(--text-2);
	}

	.metric-label {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		white-space: nowrap;
	}

	.metric-label :global(svg) {
		color: var(--text-3);
	}

	.link:hover {
		color: var(--accent-strong);
		text-decoration: underline;
	}

	.backup-import {
		display: flex;
		align-items: center;
		gap: 8px;
		flex: 1;
		min-width: 260px;
		max-width: 540px;
	}

	.backup-input {
		flex: 1;
		min-width: 0;
		height: 36px;
		padding: 0 12px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		color: var(--text);
		font-size: var(--text-small);
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.backup-input::placeholder {
		color: var(--text-3);
	}

	.backup-input:focus {
		outline: none;
		border-color: var(--focus);
	}

	.update-dialog {
		display: flex;
		flex-direction: column;
		gap: 12px;
		margin-top: var(--space-2);
	}

	.update-lead {
		font-size: var(--text-small);
		color: var(--text-2);
		line-height: 1.5;
	}

	.update-facts {
		display: flex;
		flex-direction: column;
		gap: 6px;
		padding: 10px 12px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
	}

	.update-facts li {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		font-size: var(--text-small);
		color: var(--text-3);
	}

	.update-facts strong {
		color: var(--text);
		font-weight: 500;
	}

	.update-notes {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.update-notes-label {
		font-size: var(--text-caption);
		color: var(--text-3);
		text-transform: uppercase;
		letter-spacing: 0.04em;
	}

	.update-notes p {
		max-height: 150px;
		overflow-y: auto;
		padding: 8px 10px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		font-size: var(--text-small);
		color: var(--text-2);
		line-height: 1.5;
		white-space: pre-wrap;
	}

	.update-progress {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.update-progress-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		font-size: var(--text-small);
		color: var(--text-2);
	}
</style>
