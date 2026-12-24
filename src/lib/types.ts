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
}

export interface CleanupItem {
  id: string;
  path: string;
  label: string;
  bytes: number;
  isDir: boolean;
  category: string;
  risk: "safe" | "caution";
  requiresAdmin: boolean;
  kind: string;
}

export interface CleanupCategory {
  id: string;
  name: string;
  description: string;
  icon: string;
  risk: "safe" | "caution";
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
}

export interface InstalledApp {
  name: string;
  version: string;
  publisher: string;
  installLocation: string;
  uninstallString: string;
  sizeBytes: number;
}

export interface LeftoverItem {
  id: string;
  name: string;
  path: string;
  root: string;
  bytes: number;
  fileCount: number;
  reason: string;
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

export interface PurgeBinEntry {
  id: string;
  originalName: string;
  path: string;
  bytes: number;
}
