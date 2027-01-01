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
		border-radius: 13px;
		font-weight: 620;
		line-height: 1;
		white-space: nowrap;
		border: 1px solid transparent;
		transition:
			background-color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			filter var(--dur-fast) var(--ease-out),
			scale 0.18s cubic-bezier(0.2, 0.9, 0.2, 1),
			opacity var(--dur-fast) var(--ease-out);
	}

	.btn.md {
		height: 40px;
		padding: 0 16px;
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
		scale: 0.965;
	}

	.btn:disabled {
		opacity: 0.5;
	}

	.btn.primary {
		background: linear-gradient(135deg, var(--accent), var(--accent-2));
		color: var(--on-accent);
		border-color: transparent;
		box-shadow:
			0 12px 24px -12px var(--accent-glow),
			inset 0 1px 0 rgba(255, 255, 255, 0.26);
	}

	.btn.primary:hover:not(:disabled) {
		filter: brightness(1.06);
	}

	.btn.secondary {
		background: var(--surface-1);
		backdrop-filter: blur(14px);
		-webkit-backdrop-filter: blur(14px);
		color: var(--text);
		border-color: var(--card-border);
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
		background: var(--surface-active);
		color: var(--text);
	}

	.btn.hero {
		background: var(--surface-1);
		backdrop-filter: blur(14px);
		-webkit-backdrop-filter: blur(14px);
		color: var(--text);
		border-color: var(--card-border);
	}

	.btn.hero:hover:not(:disabled) {
		background: var(--surface-hover);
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

	:global([data-profile='low']) .btn.secondary,
	:global([data-profile='low']) .btn.hero {
		background: var(--surface-solid);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
</style>
