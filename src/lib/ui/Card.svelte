<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		padding?: 'md' | 'none';
		children?: Snippet;
		class?: string;
	}

	let { padding = 'md', children, class: className = '' }: Props = $props();
</script>

<div class="card {padding} {className}">
	{@render children?.()}
</div>

<style>
	.card {
		background: var(--surface-1);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-1);
	}

	.card.md {
		padding: var(--space-6);
	}

	.card.none {
		padding: 0;
		overflow: hidden;
	}
</style>
