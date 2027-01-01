<script lang="ts">
	import Icon from './Icon.svelte';

	interface Props {
		label: string;
		value: string;
		sub?: string;
		icon?: string;
		tone?: 'default' | 'accent' | 'warning' | 'danger' | 'success';
		progress?: number | null;
		meterTone?: 'accent' | 'cyan' | 'green';
		tint?: 'none' | 'lavender';
	}

	let {
		label,
		value,
		sub,
		icon,
		tone = 'default',
		progress = null,
		meterTone = 'accent',
		tint = 'none',
	}: Props = $props();
</script>

<div class="tile {tint}">
	<div class="top">
		{#if icon}
			<span class="icon {tone}"><Icon name={icon} size={13} /></span>
		{/if}
		<span class="label">{label}</span>
	</div>
	<div class="value tabular {tone}">{value}</div>
	{#if progress !== null}
		<div class="meter {meterTone}" aria-hidden="true">
			<i style={`width:${Math.min(100, Math.max(0, progress))}%`}></i>
		</div>
	{/if}
	{#if sub}
		<div class="sub">{sub}</div>
	{/if}
</div>

<style>
	.tile {
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding: 15px 17px 16px;
		background: var(--card-sheen), var(--surface-1);
		backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		-webkit-backdrop-filter: blur(var(--glass-blur)) saturate(145%);
		border: 1px solid var(--card-border);
		border-radius: var(--radius-stat);
		box-shadow: var(--card-shadow);
		min-width: 0;
		transition:
			translate var(--dur-base) var(--ease-out),
			box-shadow var(--dur-base) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out);
	}

	.tile.lavender {
		background:
			var(--card-sheen),
			linear-gradient(155deg, rgba(236, 231, 255, 0.78), rgba(255, 255, 255, 0.5));
	}

	:global([data-theme='dark']) .tile.lavender {
		background: var(--card-sheen), linear-gradient(155deg, rgba(66, 52, 162, 0.5), rgba(22, 18, 58, 0.56));
	}

	.tile:hover {
		translate: 0 -2px;
		box-shadow:
			0 26px 48px -30px rgba(47, 30, 155, 0.5),
			inset 0 1px 0 rgba(255, 255, 255, 0.84);
	}

	:global([data-profile='low']) .tile {
		background: var(--surface-solid);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}

	.top {
		display: flex;
		align-items: center;
		gap: 6px;
	}

	.label {
		font-size: 10.5px;
		font-weight: 600;
		color: var(--text-2);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.icon {
		display: inline-flex;
		color: var(--accent);
		flex-shrink: 0;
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
		margin-top: 5px;
		font-size: 26px;
		font-weight: 680;
		line-height: 1.08;
		letter-spacing: -0.035em;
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

	.meter {
		height: 4px;
		margin-top: 8px;
		border-radius: var(--radius-pill);
		background: var(--surface-3);
		overflow: hidden;
	}

	.meter i {
		display: block;
		height: 100%;
		border-radius: inherit;
		background: linear-gradient(90deg, var(--accent), var(--accent-2));
		transition: width var(--dur-base) var(--ease-out);
	}

	.meter.cyan i {
		background: linear-gradient(90deg, #27a2d4, var(--cyan));
	}

	.meter.green i {
		background: linear-gradient(90deg, var(--success), #62d6ac);
	}

	.sub {
		margin-top: 7px;
		font-size: 9.5px;
		line-height: 1.35;
		color: var(--text-3);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
