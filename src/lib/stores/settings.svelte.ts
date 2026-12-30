import { getSettings, profileDetect, setSettings, taskbarConfigure } from '../api';
import type { AppSettings, ProfileInfo } from '../types';

const DEFAULTS: AppSettings = {
	schemaVersion: 1,
	theme: 'system',
	reducedMotion: 'system',
	performanceProfile: 'auto',
	monitorIntervalMs: 2000,
	purgeBinRetentionDays: 30,
	excludedPaths: [],
	unusedAppMonths: 6,
	taskbarEnabled: false,
	taskbarIntervalMs: 2000,
	taskbarClickThrough: true,
		taskbarMetrics: {
		showNetwork: true,
		showCpu: true,
		showGpu: true,
		showMem: true,
		showDisk: true,
	},
	launchAtStartup: false,
};

class SettingsStore {
	value = $state<AppSettings>({
		...DEFAULTS,
		taskbarMetrics: { ...DEFAULTS.taskbarMetrics },
	});
	profile = $state<ProfileInfo | null>(null);
	loaded = $state(false);
	private listenersBound = false;

	async init() {
		if (this.loaded) return;
		try {
			const [settings, profile] = await Promise.all([getSettings(), profileDetect()]);
			this.value = {
				...DEFAULTS,
				...settings,
				taskbarMetrics: { ...DEFAULTS.taskbarMetrics, ...settings.taskbarMetrics },
			};
			this.profile = profile;
		} catch (e) {
			console.error('Failed to load settings', e);
		}
		this.loaded = true;
		this.apply();
		this.bindSystemListeners();
	}

	private bindSystemListeners() {
		if (this.listenersBound || typeof window === 'undefined') return;
		this.listenersBound = true;
		window
			.matchMedia('(prefers-color-scheme: dark)')
			.addEventListener('change', () => this.apply());
		window
			.matchMedia('(prefers-reduced-motion: reduce)')
			.addEventListener('change', () => this.apply());
	}

	apply() {
		if (typeof document === 'undefined') return;
		const root = document.documentElement;
		const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
		const theme =
			this.value.theme === 'system' ? (prefersDark ? 'dark' : 'light') : this.value.theme;
		root.dataset.theme = theme;

		const prefersReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
		const reduced =
			this.value.reducedMotion === 'on' ||
			(this.value.reducedMotion === 'system' && prefersReduced);
		root.dataset.motion = reduced ? 'reduced' : 'full';

		const effective =
			this.value.performanceProfile === 'auto'
				? (this.profile?.detected ?? 'balanced')
				: this.value.performanceProfile;
		root.dataset.profile = effective;
	}

	async update(patch: Partial<AppSettings>) {
		const next = { ...this.value, ...patch };
		this.value = next;
		this.apply();
		try {
			const saved = await setSettings(next);
			this.value = saved;
			this.apply();
			try {
				await taskbarConfigure(saved);
			} catch (e) {
				console.error('Failed to configure taskbar monitor', e);
			}
			if (patch.performanceProfile) {
				this.profile = await profileDetect();
				this.apply();
			}
		} catch (e) {
			console.error('Failed to save settings', e);
		}
	}

	/** Replaces local state with settings returned by the backend (e.g. after an import). */
	async adopt(next: AppSettings) {
		this.value = {
			...DEFAULTS,
			...next,
			taskbarMetrics: { ...DEFAULTS.taskbarMetrics, ...next.taskbarMetrics },
		};
		try {
			this.profile = await profileDetect();
		} catch (e) {
			console.error('Failed to refresh machine profile', e);
		}
		this.apply();
	}
}

export const settings = new SettingsStore();
