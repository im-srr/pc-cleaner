<script lang="ts">
	import Icon from './Icon.svelte';

	interface Props {
		value?: string;
		placeholder?: string;
		onInput?: (value: string) => void;
	}

	let { value = $bindable(''), placeholder = 'Search', onInput }: Props = $props();
</script>

<label class="search">
	<Icon name="search" size={16} />
	<input
		type="search"
		bind:value
		{placeholder}
		oninput={() => onInput?.(value)}
		aria-label={placeholder}
	/>
	{#if value}
		<button type="button" class="clear" aria-label="Clear search" onclick={() => { value = ''; onInput?.(''); }}>
			<Icon name="x" size={14} />
		</button>
	{/if}
</label>

<style>
	.search {
		position: relative;
		display: flex;
		align-items: center;
		gap: 8px;
		height: 34px;
		padding: 0 10px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		color: var(--text-3);
		flex: 1;
		max-width: 340px;
		transition:
			border-color var(--dur-fast) var(--ease-out),
			background-color var(--dur-fast) var(--ease-out);
	}

	.search:focus-within {
		border-color: var(--focus);
		background: var(--surface-1);
	}

	input {
		flex: 1;
		width: 100%;
		min-width: 0;
		background: transparent;
		border: none;
		font-size: var(--text-body-sm);
		color: var(--text);
	}

	input::placeholder {
		color: var(--text-3);
	}

	input::-webkit-search-cancel-button {
		display: none;
	}

	.clear {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 22px;
		height: 22px;
		border-radius: 50%;
		color: var(--text-3);
	}

	.clear:hover {
		background: var(--surface-hover);
		color: var(--text);
	}
</style>
