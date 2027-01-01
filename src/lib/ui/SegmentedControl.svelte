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
	let moving = $state(false);
	let moveTimer: ReturnType<typeof setTimeout> | undefined;

	let index = $derived(Math.max(0, options.findIndex((o) => o.value === value)));

	function select(next: T) {
		if (value === next) return;
		value = next;
		onChange?.(next);
		moving = false;
		queueMicrotask(() => {
			moving = true;
			clearTimeout(moveTimer);
			moveTimer = setTimeout(() => {
				moving = false;
			}, 470);
		});
	}
</script>

<div
	class={`segmented ${size}${moving ? ' is-moving' : ''}`}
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
			onclick={() => select(option.value)}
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
		border: 1px solid var(--card-border);
		border-radius: 14px;
		box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.3);
		isolation: isolate;
	}

	.thumb {
		position: absolute;
		top: 4px;
		bottom: 4px;
		left: 4px;
		width: calc((100% - 8px) / var(--count));
		border-radius: 10px;
		background: var(--card-sheen), var(--surface-1);
		border: 1px solid var(--card-border);
		box-shadow:
			var(--shadow-1),
			inset 0 1px 0 rgba(255, 255, 255, 0.7);
		translate: calc(var(--index) * 100%) 0;
		transition: translate 480ms cubic-bezier(0.3, 1.28, 0.4, 1);
		z-index: -1;
		overflow: hidden;
		pointer-events: none;
	}

	.thumb::after {
		content: '';
		position: absolute;
		inset: 2px 8px auto 8px;
		height: 42%;
		border-radius: 8px;
		background: linear-gradient(180deg, rgba(255, 255, 255, 0.62), transparent);
		opacity: 0.55;
	}

	.segmented.is-moving .thumb {
		animation: segLiquidMorph 460ms cubic-bezier(0.22, 1.1, 0.35, 1);
	}

	@keyframes segLiquidMorph {
		0% {
			scale: 1 1;
			border-radius: 10px;
		}
		30% {
			scale: 1.1 0.86;
			border-radius: 14px;
		}
		64% {
			scale: 0.96 1.05;
			border-radius: 9px;
		}
		100% {
			scale: 1 1;
			border-radius: 10px;
		}
	}

	.segment {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		height: 30px;
		padding: 0 14px;
		font-size: var(--text-body-sm);
		font-weight: 560;
		color: var(--text-3);
		border-radius: 10px;
		white-space: nowrap;
		transition:
			color var(--dur-fast) var(--ease-out),
			scale 0.18s var(--ease-out);
	}

	.segment:hover {
		color: var(--text-2);
	}

	.segment:active {
		scale: 0.96;
	}

	.segment.active {
		color: var(--accent-strong);
		font-weight: 640;
	}

	.segmented.sm .segment {
		height: 26px;
		padding: 0 10px;
		font-size: var(--text-small);
	}
</style>
