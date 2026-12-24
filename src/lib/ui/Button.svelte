<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';

	interface Props {
		variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'soft' | 'hero';
		size?: 'sm' | 'md';
		icon?: string;
		trailingIcon?: string;
		disabled?: boolean;
		loading?: boolean;
		title?: string;
		type?: 'button' | 'submit';
		onclick?: (event: MouseEvent) => void;
		children?: Snippet;
		ariaLabel?: string;
	}

	let {
		variant = 'secondary',
		size = 'md',
		icon,
		trailingIcon,
		disabled = false,
		loading = false,
		title,
		type = 'button',
		onclick,
		children,
		ariaLabel,
	}: Props = $props();
</script>

<button
	{type}
	class={`btn ${variant} ${size}${loading ? ' loading' : ''}`}
	{title}
	{disabled}
	aria-label={ariaLabel}
	onclick={onclick}
>
	{#if loading}
		<span class="spinner" aria-hidden="true"></span>
	{:else if icon}
		<Icon name={icon} size={size === 'sm' ? 15 : 17} />
	{/if}
	{#if children}
		<span class="label">{@render children()}</span>
	{/if}
	{#if trailingIcon}
		<Icon name={trailingIcon} size={size === 'sm' ? 14 : 16} />
	{/if}
</button>

<style>
	.btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		border-radius: var(--radius-md);
		font-weight: 500;
		line-height: 1;
		white-space: nowrap;
		border: 1px solid transparent;
		transition:
			background-color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			transform var(--dur-micro) var(--ease-out),
			opacity var(--dur-fast) var(--ease-out);
	}

	.btn.md {
		height: 36px;
		padding: 0 14px;
		font-size: var(--text-body-sm);
	}

	.btn.sm {
		height: 30px;
		padding: 0 10px;
		font-size: var(--text-small);
		border-radius: var(--radius-sm);
		gap: 6px;
	}

	.btn:active:not(:disabled) {
		transform: scale(0.98) translateY(1px);
	}

	.btn:disabled {
		opacity: 0.5;
	}

	.btn.primary {
		background: var(--accent);
		color: var(--on-accent);
		border-color: var(--accent);
	}

	.btn.primary:hover:not(:disabled) {
		background: var(--accent-strong);
		border-color: var(--accent-strong);
	}

	.btn.secondary {
		background: var(--surface-2);
		color: var(--text);
		border-color: var(--hairline);
		box-shadow: var(--shadow-1);
	}

	.btn.secondary:hover:not(:disabled) {
		background: var(--surface-hover);
		border-color: var(--hairline-strong);
	}

	.btn.ghost {
		background: transparent;
		color: var(--text-2);
	}

	.btn.ghost:hover:not(:disabled) {
		background: var(--surface-hover);
		color: var(--text);
	}

	.btn.soft {
		background: var(--accent-soft);
		color: var(--accent-strong);
		border-color: transparent;
	}

	.btn.soft:hover:not(:disabled) {
		background: var(--accent-soft);
		color: var(--text);
	}

	.btn.hero {
		background: var(--hero-row);
		color: var(--hero-text);
		border-color: var(--hero-hairline);
	}

	.btn.hero:hover:not(:disabled) {
		background: var(--hero-row-hover);
	}

	.btn.danger {
		background: var(--danger);
		color: #fff;
		border-color: var(--danger);
	}

	.btn.danger:hover:not(:disabled) {
		filter: brightness(1.07);
	}

	.spinner {
		width: 14px;
		height: 14px;
		border-radius: 50%;
		border: 2px solid currentColor;
		border-top-color: transparent;
		animation: spin 0.8s linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
</style>
