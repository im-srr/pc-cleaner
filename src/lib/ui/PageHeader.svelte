<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		subtitle?: string;
		children?: Snippet;
	}

	let { title, subtitle, children }: Props = $props();
</script>

<header class="page-header">
	<div class="titles">
		<h1>{title}</h1>
		{#if subtitle}
			<p>{subtitle}</p>
		{/if}
	</div>
	{#if children}
		<div class="actions">{@render children()}</div>
	{/if}
</header>

<style>
	.page-header {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--space-4);
		flex-wrap: wrap;
		margin-bottom: var(--space-6);
	}

	.titles {
		min-width: 0;
	}

	h1 {
		font-size: var(--text-h1);
		line-height: var(--leading-h1);
		font-weight: 600;
		letter-spacing: -0.02em;
		color: var(--text);
	}

	p {
		margin-top: 4px;
		font-size: var(--text-body-sm);
		color: var(--text-2);
		max-width: 68ch;
	}

	.actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		flex-wrap: wrap;
	}
</style>
