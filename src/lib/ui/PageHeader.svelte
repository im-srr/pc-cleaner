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
		margin-bottom: var(--space-4);
		padding: 4px 4px 0;
	}

	.titles {
		min-width: 0;
	}

	h1 {
		font-size: var(--text-h1);
		line-height: 1.1;
		font-weight: 680;
		letter-spacing: -0.035em;
		color: var(--text);
	}

	p {
		margin-top: 5px;
		font-size: var(--text-small);
		color: var(--text-2);
		max-width: 68ch;
		line-height: 1.5;
	}

	.actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		flex-wrap: wrap;
	}
</style>
