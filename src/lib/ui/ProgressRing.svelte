<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		value: number;
		size?: number;
		stroke?: number;
		children?: Snippet;
	}

	let { value, size = 132, stroke = 10, children }: Props = $props();

	let radius = $derived((size - stroke) / 2);
	let circumference = $derived(2 * Math.PI * radius);
	let clamped = $derived(Math.min(100, Math.max(0, value)));
	let offset = $derived(circumference * (1 - clamped / 100));
</script>

<div class="ring" style={`width:${size}px;height:${size}px`}>
	<svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
		<circle
			cx={size / 2}
			cy={size / 2}
			r={radius}
			fill="none"
			stroke="var(--surface-3)"
			stroke-width={stroke}
		/>
		<circle
			class="arc"
			cx={size / 2}
			cy={size / 2}
			r={radius}
			fill="none"
			stroke="var(--accent)"
			stroke-width={stroke}
			stroke-linecap="round"
			stroke-dasharray={circumference}
			stroke-dashoffset={offset}
			transform={`rotate(-90 ${size / 2} ${size / 2})`}
		/>
	</svg>
	<div class="content">
		{@render children?.()}
	</div>
</div>

<style>
	.ring {
		position: relative;
		flex-shrink: 0;
	}

	svg {
		display: block;
	}

	.arc {
		transition: stroke-dashoffset 500ms var(--ease-out);
	}

	.content {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		text-align: center;
	}
</style>
