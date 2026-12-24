<script lang="ts">
	interface Props {
		checked?: boolean;
		onChange?: (value: boolean) => void;
		label?: string;
		disabled?: boolean;
	}

	let { checked = $bindable(false), onChange, label = '', disabled = false }: Props = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	class={`switch${checked ? ' on' : ''}`}
	{disabled}
	onclick={() => {
		if (disabled) return;
		checked = !checked;
		onChange?.(checked);
	}}
>
	<span class="thumb"></span>
</button>

<style>
	.switch {
		position: relative;
		width: 38px;
		height: 22px;
		border-radius: var(--radius-pill);
		background: var(--surface-3);
		border: 1px solid var(--hairline);
		flex-shrink: 0;
		transition:
			background-color var(--dur-base) var(--ease-out),
			border-color var(--dur-base) var(--ease-out);
	}

	.switch.on {
		background: var(--accent);
		border-color: var(--accent);
	}

	.switch:disabled {
		opacity: 0.5;
	}

	.thumb {
		position: absolute;
		top: 2px;
		left: 2px;
		width: 16px;
		height: 16px;
		border-radius: 50%;
		background: var(--text);
		box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25);
		transition: transform var(--dur-base) var(--ease-spring);
	}

	.switch.on .thumb {
		transform: translateX(16px);
		background: var(--on-accent);
	}
</style>
