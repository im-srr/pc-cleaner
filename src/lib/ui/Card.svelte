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
		background: var(--card-sheen), var(--surface-1);
		backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		-webkit-backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		border: 1px solid var(--card-border);
		border-radius: var(--radius-xl);
		box-shadow: var(--card-shadow);
		transition:
			border-color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-base) var(--ease-out);
	}

	.card.md {
		padding: var(--space-6);
	}

	.card.none {
		padding: 0;
		overflow: hidden;
	}

	:global([data-profile='low']) .card {
		background: var(--surface-solid);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}
</style>
