import { invoke } from '@tauri-apps/api/core';
import type {
	ActivityEntry,
	AppSettings,
	CleanReport,
	CleanupCategory,
	CleanupItem,
	InstalledApp,
	JobResult,
	LeftoverItem,
	ProcessInfo,
	ProfileInfo,
	PurgeBinEntry,
	RegistryBackupInfo,
	RegistryIssue,
	SystemStats,
	TweakItem,
} from './types';

export function newJobId(): string {
	if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) {
		return crypto.randomUUID();
	}
	return `${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

export const scanCleanup = (jobId: string) =>
	invoke<JobResult<CleanupCategory[]>>('scan_cleanup', { jobId });

export const cleanCleanup = (items: CleanupItem[], isAdmin: boolean, jobId: string) =>
	invoke<CleanReport>('clean_cleanup', { items, isAdmin, jobId });

export const scanLeftovers = (jobId: string) =>
	invoke<JobResult<LeftoverItem[]>>('scan_leftovers', { jobId });

export const cleanLeftovers = (items: LeftoverItem[], jobId: string) =>
	invoke<CleanReport>('clean_leftovers', { items, jobId });

export const scanRegistry = (jobId: string) =>
	invoke<JobResult<RegistryIssue[]>>('scan_registry', { jobId });

export const cleanRegistry = (items: RegistryIssue[], isAdmin: boolean, jobId: string) =>
	invoke<CleanReport>('clean_registry', { items, isAdmin, jobId });

export const listInstalledApps = () => invoke<InstalledApp[]>('list_installed_apps');

export const uninstallApp = (hive: string, keyPath: string) =>
	invoke<string>('uninstall_app', { hive, keyPath });

export const scanLeftoversForApp = (
	request: { name: string; publisher: string; installLocation: string },
	jobId: string,
) => invoke<JobResult<LeftoverItem[]>>('scan_leftovers_for_app', { request, jobId });

export const getSystemStats = () => invoke<SystemStats | null>('get_system_stats');

export const getTopProcesses = (limit: number) =>
	invoke<ProcessInfo[]>('get_top_processes', { limit });

export const killProcess = (pid: number, name: string) =>
	invoke<void>('kill_process', { pid, name });

export const monitorSetActive = (active: boolean, intervalMs?: number, full?: boolean) =>
	invoke<void>('monitor_set_active', { active, intervalMs, full });

export const jobCancel = (jobId: string) => invoke<boolean>('job_cancel', { jobId });

export const listPurgeBin = () => invoke<PurgeBinEntry[]>('list_purge_bin');

export const restorePurgeBin = (entryId: string) =>
	invoke<string>('restore_purge_bin', { entryId });

export const deletePurgeBinEntry = (entryId: string) =>
	invoke<void>('delete_purge_bin_entry', { entryId });

export const emptyPurgeBin = () => invoke<CleanReport>('empty_purge_bin');

export const prunePurgeBin = () => invoke<CleanReport>('prune_purge_bin');

export const getSettings = () => invoke<AppSettings>('get_settings');

export const setSettings = (settings: AppSettings) =>
	invoke<AppSettings>('set_settings', { settings });

export const taskbarConfigure = (settings: AppSettings) =>
	invoke<void>('taskbar_configure', { settings });

export const profileDetect = () => invoke<ProfileInfo>('profile_detect');

export const listActivity = (limit?: number) =>
	invoke<ActivityEntry[]>('list_activity', { limit });

export const clearActivity = () => invoke<void>('clear_activity');

export const restartElevated = () => invoke<void>('restart_elevated');

export const listRegistryBackups = () => invoke<RegistryBackupInfo[]>('list_registry_backups');

export const restoreRegistryBackup = (id: string) =>
	invoke<void>('restore_registry_backup', { id });

export const adminStatus = () => invoke<boolean>('admin_status');

export const openReleases = () => invoke<void>('open_releases');

export const openRepo = () => invoke<void>('open_repo');

export const openDataFolder = () => invoke<void>('open_data_folder');

export const listStoreApps = () => invoke<import('./types').StoreApp[]>('list_store_apps');

export const listBloatware = () => invoke<import('./types').BloatwareEntry[]>('list_bloatware');

export const removeBloatware = (packageName: string) =>
	invoke<string>('remove_bloatware', { packageName });

export const removeStoreApp = (fullName: string) =>
	invoke<string>('remove_store_app', { fullName });

export const listStartup = () => invoke<import('./types').StartupItem[]>('list_startup');

export const setStartupEnabled = (item: import('./types').StartupItem, enabled: boolean) =>
	invoke<void>('set_startup_enabled', { item, enabled });

export const removeStartup = (item: import('./types').StartupItem) =>
	invoke<void>('remove_startup', { item });

export const openStartupLocation = (item: import('./types').StartupItem) =>
	invoke<void>('open_startup_location', { item });

export const scanClutter = (kind: 'large' | 'dev' | 'installers' | 'empty', jobId: string) =>
	invoke<JobResult<import('./types').ClutterItem[]>>('scan_clutter', { kind, jobId });

export const deleteClutter = (items: import('./types').ClutterDeleteItem[], jobId: string) =>
	invoke<import('./types').CleanReport>('delete_clutter', { items, jobId });

export const scanDuplicates = (jobId: string) =>
	invoke<JobResult<import('./types').DuplicateGroup[]>>('scan_duplicates', { jobId });

export const analyzeFolder = (path?: string | null) =>
	invoke<import('./types').FolderAnalysis>('analyze_folder', { path: path ?? null });

export const listTweaks = () => invoke<TweakItem[]>('list_tweaks');

export const applyTweak = (id: string) => invoke<void>('apply_tweak', { id });

export const revertTweak = (id: string) => invoke<void>('revert_tweak', { id });

export const setPowerPlan = (plan: 'balanced' | 'high_performance' | 'power_saver') =>
	invoke<void>('set_power_plan', { plan });

export const revertAllTweaks = () => invoke<void>('revert_all_tweaks');

export const checkUpdates = () => invoke<import('./types').UpdateInfo>('check_updates');

export const githubStats = () => invoke<import('./types').GithubStats>('github_stats');

export const probeUpdateAsset = (url: string) =>
	invoke<number | null>('probe_update_asset', { url });

export const exportSettings = () => invoke<string>('export_settings');

export const importSettings = (path: string) => invoke<AppSettings>('import_settings', { path });

export const getAppIcon = (path: string) =>
	invoke<string | null>('get_app_icon', { path });
