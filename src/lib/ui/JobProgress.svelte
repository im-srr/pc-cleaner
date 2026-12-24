<script lang="ts">
	import { jobs } from '../stores/jobs.svelte';
	import { formatBytes } from '../format';
	import Button from './Button.svelte';
	import ProgressBar from './ProgressBar.svelte';

	interface Props {
		jobId: string | null;
		fallbackPhase?: string;
		onCancel?: () => void;
	}

	let { jobId, fallbackPhase = 'Working', onCancel }: Props = $props();
	let job = $derived(jobId ? jobs.active[jobId] : undefined);
	let phase = $derived(job?.phase || fallbackPhase);
	let pct = $derived(
		job && job.total && job.total > 0 ? Math.min(100, (job.current / job.total) * 100) : null,
	);
</script>

{#if jobId}
	<div class="job">
		<div class="row">
			<div class="phase">
				<span class="pulse"></span>
				<span>{phase}</span>
				{#if job?.message}<span class="detail">{job.message}</span>{/if}
			</div>
			<div class="meta">
				{#if job?.bytes != null}<span class="bytes tabular">{formatBytes(job.bytes)}</span>{/if}
				<Button
					variant="ghost"
					size="sm"
					onclick={() => {
						onCancel?.();
						jobs.cancel(jobId);
					}}>Cancel</Button
				>
			</div>
		</div>
		<ProgressBar value={pct} label={phase} />
	</div>
{/if}

<style>
	.job {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 12px 14px;
		background: var(--surface-2);
		border: 1px solid var(--hairline);
		border-radius: var(--radius-md);
		margin-bottom: var(--space-4);
	}

	.row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.phase {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: var(--text-body-sm);
		color: var(--text);
		min-width: 0;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.pulse {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--accent);
		flex-shrink: 0;
		animation: pulse 1.2s ease-in-out infinite;
	}

	.detail {
		color: var(--text-3);
		font-size: var(--text-small);
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.meta {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}

	.bytes {
		font-size: var(--text-small);
		color: var(--text-2);
	}

	@keyframes pulse {
		0%,
		100% {
			opacity: 0.4;
			transform: scale(0.85);
		}
		50% {
			opacity: 1;
			transform: scale(1);
		}
	}
</style>
