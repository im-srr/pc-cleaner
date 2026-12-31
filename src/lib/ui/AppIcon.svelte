<script lang="ts">
	import { onMount } from 'svelte';
	import { getAppIcon } from '../api';
	import Icon from './Icon.svelte';

	interface Props {
		path?: string;
		size?: number;
		fallback?: string;
	}

	let { path = '', size = 20, fallback = 'apps' }: Props = $props();
	let src = $state<string | null>(null);
	const cache = new Map<string, string | null>();

	$effect(() => {
		const target = path;
		if (!target) {
			src = null;
			return;
		}
		if (cache.has(target)) {
			src = cache.get(target) ?? null;
			return;
		}
		let cancelled = false;
		getAppIcon(target)
			.then((value) => {
				cache.set(target, value);
				if (!cancelled) src = value;
			})
			.catch(() => {
				cache.set(target, null);
				if (!cancelled) src = null;
			});
		return () => {
			cancelled = true;
		};
	});
</script>

{#if src}
	<img class="app-icon" {src} width={size} height={size} alt="" loading="lazy" />
{:else}
	<Icon name={fallback} size={size} />
{/if}

<style>
	.app-icon {
		display: block;
		object-fit: contain;
		border-radius: 4px;
		flex-shrink: 0;
	}
</style>
