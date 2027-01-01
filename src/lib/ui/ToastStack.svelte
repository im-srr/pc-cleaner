<script lang="ts">
	import { toasts } from '../stores/toasts.svelte';
	import Icon from './Icon.svelte';

	const icons: Record<string, string> = {
		success: 'shield-check',
		error: 'alert',
		info: 'info',
		warning: 'alert',
	};
</script>

<div class="toasts" aria-live="polite">
	{#each toasts.items as toast (toast.id)}
		<div class="toast {toast.type}" role="status">
			<span class="t-icon"><Icon name={icons[toast.type] ?? 'info'} size={17} /></span>
			<div class="t-body">
				<div class="t-title">{toast.title}</div>
				{#if toast.message}<div class="t-msg">{toast.message}</div>{/if}
				{#if toast.actionLabel && toast.onAction}
					<button
						type="button"
						class="t-action"
						onclick={() => {
							toast.onAction?.();
							toasts.dismiss(toast.id);
						}}>{toast.actionLabel}</button
					>
				{/if}
			</div>
			<button type="button" class="t-close" aria-label="Dismiss notification" onclick={() => toasts.dismiss(toast.id)}>
				<Icon name="x" size={14} />
			</button>
			{#if toast.duration > 0}
				<span class="t-timer" style={`animation-duration:${toast.duration}ms`}></span>
			{/if}
		</div>
	{/each}
</div>

<style>
	.toasts {
		position: fixed;
		right: var(--space-6);
		bottom: var(--space-6);
		z-index: 1100;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		width: min(380px, calc(100vw - 48px));
		pointer-events: none;
	}

	.toast {
		position: relative;
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
		padding: 12px 12px 12px 14px;
		background: var(--card-sheen), var(--surface-solid);
		backdrop-filter: blur(22px) saturate(145%);
		-webkit-backdrop-filter: blur(22px) saturate(145%);
		border: 1px solid var(--card-border);
		border-radius: var(--radius-lg);
		box-shadow: var(--card-shadow);
		overflow: hidden;
		pointer-events: auto;
		animation: toastIn var(--dur-base) var(--ease-spring);
	}

	.toast:hover .t-timer {
		animation-play-state: paused;
	}

	.t-icon {
		display: inline-flex;
		margin-top: 1px;
		color: var(--accent);
	}

	.toast.success .t-icon {
		color: var(--success);
	}

	.toast.warning .t-icon {
		color: var(--warning);
	}

	.toast.error .t-icon {
		color: var(--danger);
	}

	.t-body {
		flex: 1;
		min-width: 0;
	}

	.t-title {
		font-size: var(--text-body-sm);
		font-weight: 500;
		color: var(--text);
	}

	.t-msg {
		margin-top: 2px;
		font-size: var(--text-small);
		color: var(--text-2);
		word-break: break-word;
	}

	.t-action {
		margin-top: 6px;
		font-size: var(--text-small);
		font-weight: 500;
		color: var(--accent);
	}

	.t-action:hover {
		color: var(--accent-strong);
	}

	.t-close {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 24px;
		height: 24px;
		border-radius: var(--radius-sm);
		color: var(--text-3);
		flex-shrink: 0;
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.t-close:hover {
		background: var(--surface-hover);
		color: var(--text);
	}

	.t-timer {
		position: absolute;
		left: 0;
		bottom: 0;
		height: 2px;
		width: 100%;
		background: var(--accent);
		transform-origin: left center;
		animation: shrink linear forwards;
	}

	.toast.success .t-timer {
		background: var(--success);
	}

	.toast.warning .t-timer {
		background: var(--warning);
	}

	.toast.error .t-timer {
		background: var(--danger);
	}

	@keyframes toastIn {
		from {
			opacity: 0;
			transform: translateY(8px) scale(0.98);
		}
	}

	@keyframes shrink {
		from {
			transform: scaleX(1);
		}
		to {
			transform: scaleX(0);
		}
	}
</style>
