export interface CpuStats {
	brand: string;
	usage: number;
	perCore: number[];
	cores: number;
	frequencyMhz: number;
}

export interface MemoryStats {
	total: number;
	used: number;
	available: number;
	percent: number;
	swapTotal: number;
	swapUsed: number;
}

export interface DiskStats {
	name: string;
	mountPoint: string;
	fileSystem: string;
	total: number;
	used: number;
	free: number;
	percent: number;
	removable: boolean;
}

export interface GpuInfo {
	name: string;
	vendor: string;
	vram: number;
}

export interface NetworkStats {
	receivedPerSec: number;
	transmittedPerSec: number;
	totalReceived: number;
	totalTransmitted: number;
}

export interface SystemStats {
	cpu: CpuStats;
	memory: MemoryStats;
	disks: DiskStats[];
	gpus: GpuInfo[];
	network: NetworkStats;
	uptimeSecs: number;
	hostname: string;
	osName: string;
	osVersion: string;
	processCount: number;
	isAdmin: boolean;
}

export interface ProcessInfo {
	pid: number;
	name: string;
	cpu: number;
	memory: number;
	exe: string;
	appName: string;
	isSystem32: boolean;
	isUnnecessary: boolean;
	isImportant: boolean;
	description: string;
	diskBps: number;
	networkBps: number;
}

export interface CleanupItem {
	id: string;
	path: string;
	label: string;
	bytes: number;
	isDir: boolean;
	category: string;
	risk: 'safe' | 'caution';
	requiresAdmin: boolean;
	kind: string;
}

export interface CleanupCategory {
	id: string;
	name: string;
	description: string;
	icon: string;
	risk: 'safe' | 'caution';
	requiresAdmin: boolean;
	items: CleanupItem[];
	totalBytes: number;
}

export interface CleanReport {
	freedBytes: number;
	deletedCount: number;
	failedCount: number;
	errors: string[];
	backupPath: string | null;
	cancelled: boolean;
	movedIds: string[];
	skippedIds: string[];
}

export interface LeftoverItem {
	id: string;
	name: string;
	path: string;
	root: string;
	bytes: number;
	fileCount: number;
	reason: string;
	confidence: string;
	sourceApp: string;
}

export interface RegistryIssue {
	id: string;
	hive: string;
	keyPath: string;
	valueName: string | null;
	label: string;
	detail: string;
	category: string;
	requiresAdmin: boolean;
}

export interface InstalledApp {
	id: string;
	hive: string;
	keyPath: string;
	requiresAdmin: boolean;
	name: string;
	version: string;
	publisher: string;
	installLocation: string;
	displayIcon?: string;
	uninstallString: string;
	sizeBytes: number;
	installDate: string;
	ageMonths: number | null;
	unusedCandidate: boolean;
}

export interface PurgeBinEntry {
	id: string;
	originalName: string;
	originalPath: string;
	entryType: 'file' | 'dir';
	bytes: number;
	deletedAt: number;
	category: string;
	source: string;
}

export interface TaskbarMetrics {
	showNetwork: boolean;
	showCpu: boolean;
	showGpu: boolean;
	showMem: boolean;
	showDisk: boolean;
}

export interface AppSettings {
	schemaVersion: number;
	theme: 'system' | 'light' | 'dark';
	reducedMotion: 'system' | 'on' | 'off';
	performanceProfile: 'auto' | 'low' | 'balanced' | 'full';
	monitorIntervalMs: number;
	purgeBinRetentionDays: number;
	excludedPaths: string[];
	unusedAppMonths: number;
	taskbarEnabled: boolean;
	taskbarIntervalMs: number;
	taskbarClickThrough: boolean;
	taskbarMetrics: TaskbarMetrics;
	launchAtStartup: boolean;
}

export interface ProfileInfo {
	mode: string;
	detected: 'low' | 'balanced' | 'full';
	ramBytes: number;
	cores: number;
	diskType: string;
}

export interface ActivityEntry {
	id: string;
	timestamp: number;
	kind: string;
	title: string;
	detail: string;
	bytesFreed: number;
	itemCount: number;
	backupPath: string | null;
	errors: string[];
}

export interface RegistryBackupInfo {
	id: string;
	createdAt: number;
	description: string;
	fileCount: number;
	bytes: number;
}

export interface JobResult<T> {
	data: T;
	cancelled: boolean;
}

export interface UpdateInfo {
	current: string;
	latest: string | null;
	updateAvailable: boolean;
	releaseUrl: string;
}

export interface GithubStats {
	downloads: number;
	latest: string | null;
	updateAvailable: boolean;
	releaseUrl: string;
}

export interface StoreApp {
	name: string;
	packageName: string;
	fullName: string;
	publisher: string;
	version: string;
	protected: boolean;
}

export interface BloatwareEntry {
	packageName: string;
	displayName: string;
	description: string;
	category: string;
	installed: boolean;
	fullName: string | null;
}

export interface StartupItem {
	id: string;
	name: string;
	command: string;
	source: string;
	exePath: string;
	exeExists: boolean;
	fileSize: number;
	enabled: boolean;
	requiresAdmin: boolean;
	kind: 'registry' | 'folder';
	registryHive: string | null;
	registryKey: string | null;
	approvedHive: string;
	approvedKey: string;
	valueName: string | null;
	path: string | null;
	folderPath: string;
}

export interface ClutterItem {
	id: string;
	name: string;
	path: string;
	bytes: number;
	category: string;
	detail: string;
	isDir: boolean;
}

export interface ClutterDeleteItem {
	path: string;
	isDir: boolean;
	bytes: number;
	category: string;
}

export interface DuplicateFile {
	name: string;
	path: string;
	bytes: number;
	modified: number;
}

export interface DuplicateGroup {
	id: string;
	size: number;
	totalBytes: number;
	reclaimableBytes: number;
	files: DuplicateFile[];
}

export interface FolderChild {
	name: string;
	path: string;
	bytes: number;
	isDir: boolean;
	fileCount: number;
}

export interface FolderAnalysis {
	path: string;
	name: string;
	totalBytes: number;
	fileCount: number;
	children: FolderChild[];
}

export type TweakRisk = 'safe' | 'caution' | 'admin';

export interface TweakItem {
	id: string;
	title: string;
	description: string;
	category: string;
	risk: TweakRisk;
	requiresAdmin: boolean;
	applied: boolean;
	currentValue: string;
	detail: string;
}

export type PageId =
	| 'smartcare'
	| 'cleanup'
	| 'applications'
	| 'clutter'
	| 'startup'
	| 'performance'
	| 'tweaks'
	| 'registry'
	| 'purgebin'
	| 'activity'
	| 'settings';
