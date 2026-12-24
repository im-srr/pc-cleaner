<script lang="ts">
	import Icon from './Icon.svelte';

	interface Props {
		variant?: 'safe' | 'caution' | 'danger' | 'admin' | 'neutral' | 'info';
		icon?: string;
		children?: import('svelte').Snippet;
	}

	let { variant = 'neutral', icon, children }: Props = $props();
</script>

<span class="badge {variant}">
	{#if icon}<Icon name={icon} size={12} stroke={2} />{/if}
	{@render children?.()}
</span>

<style>
	.badge {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		font-size: var(--text-caption);
		font-weight: 500;
		line-height: 16px;
		white-space: nowrap;
		letter-spacing: 0.02em;
	}

	.badge.safe {
		background: var(--success-soft);
		color: var(--success);
	}

	.badge.caution {
		background: var(--warning-soft);
		color: var(--warning);
	}

	.badge.danger {
		background: var(--danger-soft);
		color: var(--danger);
	}

	.badge.admin {
		background: var(--accent-soft);
		color: var(--accent-strong);
	}

	.badge.info {
		background: var(--accent-soft);
		color: var(--accent-strong);
	}

	.badge.neutral {
		background: var(--surface-3);
		color: var(--text-2);
	}
</style>
