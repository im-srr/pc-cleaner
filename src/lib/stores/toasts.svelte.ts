export interface ToastItem {
	id: number;
	type: 'success' | 'error' | 'info' | 'warning';
	title: string;
	message?: string;
	actionLabel?: string;
	onAction?: () => void;
	duration: number;
}

let seq = 0;

class ToastStore {
	items = $state<ToastItem[]>([]);
	private timers = new Map<number, ReturnType<typeof setTimeout>>();

	push(
		type: ToastItem['type'],
		title: string,
		message?: string,
		options?: { actionLabel?: string; onAction?: () => void; duration?: number },
	) {
		const id = ++seq;
		const duration = options?.duration ?? 5500;
		const item: ToastItem = {
			id,
			type,
			title,
			message,
			actionLabel: options?.actionLabel,
			onAction: options?.onAction,
			duration,
		};
		this.items = [...this.items, item];
		if (duration > 0) {
			this.timers.set(
				id,
				setTimeout(() => this.dismiss(id), duration),
			);
		}
		return id;
	}

	success(title: string, message?: string, options?: { actionLabel?: string; onAction?: () => void }) {
		return this.push('success', title, message, options);
	}

	error(title: string, message?: string) {
		return this.push('error', title, message, { duration: 8000 });
	}

	info(
		title: string,
		message?: string,
		options?: { actionLabel?: string; onAction?: () => void; duration?: number },
	) {
		return this.push('info', title, message, options);
	}

	warning(title: string, message?: string) {
		return this.push('warning', title, message, { duration: 7000 });
	}

	dismiss(id: number) {
		const timer = this.timers.get(id);
		if (timer) {
			clearTimeout(timer);
			this.timers.delete(id);
		}
		this.items = this.items.filter((t) => t.id !== id);
	}
}

export const toasts = new ToastStore();
