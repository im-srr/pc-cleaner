<script lang="ts">
	interface Props {
		data: number[];
		max?: number;
		color?: string;
	}

	let { data, max = 100, color = 'var(--accent)' }: Props = $props();
	const width = 260;
	const height = 44;
	let points = $derived.by(() => {
		if (data.length < 2) return `0,${height} ${width},${height}`;
		return data
			.map((v, i) => {
				const x = (i / (data.length - 1)) * width;
				const y = height - (Math.min(max, Math.max(0, v)) / max) * height;
				return `${x.toFixed(1)},${y.toFixed(1)}`;
			})
			.join(' ');
	});
	let area = $derived(`0,${height} ${points} ${width},${height}`);
</script>

<svg class="spark" viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" aria-hidden="true">
	<polygon points={area} fill={color} opacity="0.12" />
	<polyline points={points} fill="none" stroke={color} stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
</svg>

<style>
	.spark {
		width: 100%;
		height: 44px;
		display: block;
		overflow: visible;
	}
</style>
