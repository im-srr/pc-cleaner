<script lang="ts">
	interface Props {
		checked?: boolean;
		indeterminate?: boolean;
		onChange?: (checked: boolean) => void;
		label?: string;
		disabled?: boolean;
	}

	let {
		checked = false,
		indeterminate = false,
		onChange,
		label = '',
		disabled = false,
	}: Props = $props();
</script>

<label class={`check${disabled ? ' disabled' : ''}`}>
	<input
		type="checkbox"
		{checked}
		{disabled}
		aria-label={label}
		indeterminate={indeterminate}
		onchange={(e) => {
			const next = (e.currentTarget as HTMLInputElement).checked;
			onChange?.(next);
		}}
	/>
	<span class={`box${checked ? ' checked' : ''}${indeterminate ? ' indeterminate' : ''}`} aria-hidden="true">
		{#if indeterminate}
			<svg viewBox="0 0 24 24" width="12" height="12"><line x1="6" y1="12" x2="18" y2="12" stroke="currentColor" stroke-width="3" stroke-linecap="round" /></svg>
		{:else if checked}
			<svg viewBox="0 0 24 24" width="14" height="14"><polyline points="20 6 9 17 4 12" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" /></svg>
		{/if}
	</span>
</label>

<style>
	.check {
		position: relative;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 18px;
		height: 18px;
		flex-shrink: 0;
		cursor: pointer;
	}

	.check.disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	input {
		position: absolute;
		inset: 0;
		opacity: 0;
		cursor: inherit;
		margin: 0;
	}

	.box {
		width: 18px;
		height: 18px;
		border-radius: 5px;
		border: 1.5px solid var(--hairline-strong);
		background: var(--surface-2);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		color: var(--on-accent);
		transition:
			background-color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-spring);
	}

	.box:active {
		transform: scale(0.92);
	}

	.box.checked,
	.box.indeterminate {
		background: var(--accent);
		border-color: var(--accent);
		transform: scale(1);
		animation: pop var(--dur-fast) var(--ease-spring);
	}

	input:focus-visible + .box {
		outline: 2px solid var(--focus);
		outline-offset: 2px;
	}

	@keyframes pop {
		0% {
			transform: scale(0.8);
		}
		100% {
			transform: scale(1);
		}
	}
</style>
