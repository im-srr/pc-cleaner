<script lang="ts" generics="T extends string">
	import Icon from './Icon.svelte';

	interface Option {
		value: T;
		label: string;
		icon?: string;
	}

	interface Props {
		options: Option[];
		value?: T;
		onChange?: (value: T) => void;
		size?: 'sm' | 'md';
	}

	let { options, value = $bindable(), onChange, size = 'md' }: Props = $props();

	let index = $derived(Math.max(0, options.findIndex((o) => o.value === value)));
</script>

<div
	class="segmented {size}"
	style={`--count:${options.length}; --index:${index}`}
	role="tablist"
>
	<span class="thumb" aria-hidden="true"></span>
	{#each options as option (option.value)}
		<button
			type="button"
			role="tab"
			aria-selected={value === option.value}
			class={`segment${value === option.value ? ' active' : ''}`}
			onclick={() => {
				value = option.value;
				onChange?.(option.value);
			}}
		>
			{#if option.icon}<Icon name={option.icon} size={15} />{/if}
			<span>{option.label}</span>
		</button>
	{/each}
</div>

<style>
	.segmented {
		position: relative;
		display: inline-grid;
		grid-auto-flow: column;
		grid-auto-columns: 1fr;
		padding: 4px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		isolation: isolate;
	}

	.thumb {
		position: absolute;
		top: 4px;
		bottom: 4px;
		left: 4px;
		width: calc((100% - 8px) / var(--count));
		border-radius: var(--radius-sm);
		background: var(--surface-1);
		border: 1px solid var(--hairline);
		box-shadow: var(--shadow-1);
		transform: translateX(calc(var(--index) * 100%));
		transition: transform var(--dur-base) var(--ease-out);
		z-index: -1;
	}

	.segment {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		height: 30px;
		padding: 0 14px;
		font-size: var(--text-body-sm);
		font-weight: 500;
		color: var(--text-3);
		border-radius: var(--radius-sm);
		white-space: nowrap;
		transition: color var(--dur-fast) var(--ease-out);
	}

	.segment:hover {
		color: var(--text-2);
	}

	.segment.active {
		color: var(--text);
	}

	.segmented.sm .segment {
		height: 26px;
		padding: 0 10px;
		font-size: var(--text-small);
	}
</style>
