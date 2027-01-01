<script lang="ts">
	interface Props {
		value?: number | null;
		label?: string;
		height?: number;
	}

	let { value = null, label, height = 6 }: Props = $props();
	let pct = $derived(value === null ? null : Math.min(100, Math.max(0, value)));
</script>

<div class="bar-wrap" aria-label={label} role="progressbar" aria-valuenow={pct ?? undefined} aria-valuemin="0" aria-valuemax="100">
	{#if pct === null}
		<div class="bar indeterminate" style={`height:${height}px`}><span></span></div>
	{:else}
		<div class="bar" style={`height:${height}px`}><span style={`transform:scaleX(${pct / 100})`}></span></div>
	{/if}
</div>

<style>
	.bar-wrap {
		width: 100%;
	}

	.bar {
		width: 100%;
		background: var(--surface-3);
		border-radius: var(--radius-pill);
		overflow: hidden;
	}

	.bar span {
		display: block;
		width: 100%;
		height: 100%;
		background: linear-gradient(90deg, var(--accent), var(--accent-2));
		border-radius: inherit;
		transform-origin: left center;
		transition: transform var(--dur-base) var(--ease-out);
	}

	.bar.indeterminate span {
		width: 40%;
		transform: none;
		animation: slide 1.15s var(--ease-out) infinite;
	}

	@keyframes slide {
		0% {
			transform: translateX(-110%);
		}
		100% {
			transform: translateX(260%);
		}
	}
</style>
