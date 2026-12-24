<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';

	interface Props {
		icon?: string;
		title: string;
		description?: string;
		children?: Snippet;
		compact?: boolean;
	}

	let { icon = 'spark', title, description, children, compact = false }: Props = $props();
</script>

<div class={`empty${compact ? ' compact' : ''}`}>
	<span class="badge-icon"><Icon name={icon} size={compact ? 20 : 26} /></span>
	<div class="titles">
		<h3>{title}</h3>
		{#if description}<p>{description}</p>{/if}
	</div>
	{#if children}
		<div class="actions">{@render children()}</div>
	{/if}
</div>

<style>
	.empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: var(--space-3);
		padding: var(--space-12) var(--space-6);
		text-align: center;
	}

	.empty.compact {
		padding: var(--space-6);
	}

	.badge-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 52px;
		height: 52px;
		border-radius: var(--radius-lg);
		background: var(--accent-soft);
		color: var(--accent);
	}

	.compact .badge-icon {
		width: 40px;
		height: 40px;
	}

	h3 {
		font-size: var(--text-lead);
		font-weight: 600;
		color: var(--text);
	}

	p {
		margin-top: 4px;
		max-width: 46ch;
		font-size: var(--text-body-sm);
		color: var(--text-2);
	}

	.actions {
		margin-top: var(--space-2);
		display: flex;
		gap: var(--space-2);
	}
</style>
