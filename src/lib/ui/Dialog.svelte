<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from './Button.svelte';

	interface Props {
		open: boolean;
		title: string;
		message?: string;
		confirmLabel?: string;
		cancelLabel?: string;
		danger?: boolean;
		onConfirm?: () => void;
		onCancel?: () => void;
		children?: Snippet;
	}

	let {
		open,
		title,
		message,
		confirmLabel = 'Confirm',
		cancelLabel = 'Cancel',
		danger = false,
		onConfirm,
		onCancel,
		children,
	}: Props = $props();

	let panel = $state<HTMLDivElement | null>(null);

	$effect(() => {
		if (open && panel) {
			panel.focus();
		}
	});
</script>

<svelte:window
	onkeydown={(e) => {
		if (open && e.key === 'Escape') onCancel?.();
	}}
/>

{#if open}
	<div class="overlay">
		<button class="scrim" aria-label="Close dialog" onclick={() => onCancel?.()}></button>
		<div class="panel" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" bind:this={panel}>
			<h2>{title}</h2>
			{#if message}<p class="message">{message}</p>{/if}
			{@render children?.()}
			<div class="actions">
				<Button variant="ghost" onclick={() => onCancel?.()}>{cancelLabel}</Button>
				<Button variant={danger ? 'danger' : 'primary'} onclick={() => onConfirm?.()}>
					{confirmLabel}
				</Button>
			</div>
		</div>
	</div>
{/if}

<style>
	.overlay {
		position: fixed;
		inset: 0;
		z-index: 1000;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: var(--space-6);
	}

	.scrim {
		position: absolute;
		inset: 0;
		background: var(--scrim);
		animation: fadeIn var(--dur-fast) var(--ease-out);
		cursor: default;
	}

	.panel {
		position: relative;
		width: min(460px, 100%);
		max-height: 80vh;
		overflow: auto;
		padding: var(--space-6);
		background: var(--card-sheen), var(--surface-solid);
		backdrop-filter: blur(28px) saturate(145%);
		-webkit-backdrop-filter: blur(28px) saturate(145%);
		border: 1px solid var(--card-border);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-2);
		animation: panelIn var(--dur-base) var(--ease-out);
	}

	h2 {
		font-size: var(--text-h3);
		line-height: var(--leading-h3);
		font-weight: 680;
		letter-spacing: -0.02em;
	}

	.message {
		margin-top: var(--space-2);
		color: var(--text-2);
		font-size: var(--text-body-sm);
		line-height: 1.55;
	}

	.actions {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-2);
		margin-top: var(--space-6);
	}

	@keyframes fadeIn {
		from {
			opacity: 0;
		}
	}

	@keyframes panelIn {
		from {
			opacity: 0;
			transform: translateY(8px) scale(0.97);
		}
	}
</style>
