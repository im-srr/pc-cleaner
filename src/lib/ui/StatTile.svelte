<script lang="ts">
	import Icon from './Icon.svelte';

	interface Props {
		label: string;
		value: string;
		sub?: string;
		icon?: string;
		tone?: 'default' | 'accent' | 'warning' | 'danger' | 'success';
	}

	let { label, value, sub, icon, tone = 'default' }: Props = $props();
</script>

<div class="tile">
	<div class="top">
		<span class="label">{label}</span>
		{#if icon}
			<span class="icon {tone}"><Icon name={icon} size={15} /></span>
		{/if}
	</div>
	<div class="value tabular {tone}">{value}</div>
	{#if sub}
		<div class="sub">{sub}</div>
	{/if}
</div>

<style>
	.tile {
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding: 14px 16px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-lg);
		min-width: 0;
		transition:
			background-color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out);
	}

	.tile:hover {
		background: var(--surface-hover);
		border-color: var(--hairline-strong);
	}

	.top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.label {
		font-size: var(--text-caption);
		font-weight: 500;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: var(--text-3);
	}

	.icon {
		display: inline-flex;
		color: var(--text-3);
	}

	.icon.accent {
		color: var(--accent);
	}

	.icon.warning {
		color: var(--warning);
	}

	.icon.danger {
		color: var(--danger);
	}

	.icon.success {
		color: var(--success);
	}

	.value {
		font-size: 26px;
		font-weight: 600;
		line-height: 32px;
		letter-spacing: -0.01em;
		color: var(--text);
	}

	.value.warning {
		color: var(--warning);
	}

	.value.danger {
		color: var(--danger);
	}

	.value.success {
		color: var(--success);
	}

	.sub {
		font-size: var(--text-small);
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
