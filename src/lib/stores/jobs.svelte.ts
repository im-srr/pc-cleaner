import { listen } from '@tauri-apps/api/event';
import { jobCancel } from '../api';

export interface ProgressEvent {
	jobId: string;
	phase: string;
	current: number;
	total: number | null;
	bytes: number | null;
	message: string | null;
}

class JobsStore {
	active = $state<Record<string, ProgressEvent>>({});
	private unlisten: (() => void) | null = null;

	async init() {
		if (this.unlisten) return;
		this.unlisten = await listen<ProgressEvent>('job://progress', (event) => {
			this.active = { ...this.active, [event.payload.jobId]: event.payload };
		});
	}

	start(jobId: string, phase = 'Starting') {
		this.active = {
			...this.active,
			[jobId]: { jobId, phase, current: 0, total: null, bytes: null, message: null },
		};
	}

	updateLocal(jobId: string, phase: string, current = 0, total: number | null = null) {
		const existing = this.active[jobId];
		this.active = {
			...this.active,
			[jobId]: {
				jobId,
				phase,
				current,
				total,
				bytes: existing?.bytes ?? null,
				message: existing?.message ?? null,
			},
		};
	}

	finish(jobId: string) {
		const next = { ...this.active };
		delete next[jobId];
		this.active = next;
	}

	get(jobId: string): ProgressEvent | undefined {
		return this.active[jobId];
	}

	async cancel(jobId: string) {
		try {
			await jobCancel(jobId);
		} catch {
			// Job may already be finished.
		}
	}
}

export const jobs = new JobsStore();
