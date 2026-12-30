<script lang="ts">
	import { onMount } from 'svelte';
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
	let now = $state(Date.now());

	function formatDuration(totalSeconds: number): string {
		const secs = Math.max(0, Math.round(totalSeconds));
		if (secs < 60) return `${secs}s`;
		const mins = Math.floor(secs / 60);
		const rem = secs % 60;
		if (mins < 60) return `${mins}m ${rem}s`;
		const hours = Math.floor(mins / 60);
		return `${hours}h ${mins % 60}m`;
	}

	let elapsed = $derived(job ? Math.max(0, (now - (job.startedAt ?? now)) / 1000) : 0);
	let eta = $derived.by(() => {
		if (!job) return null;
		if (!job.total || job.total <= 0) return null;
		if (job.current <= 0) return null;
		const remaining = Math.max(0, job.total - job.current);
		if (remaining === 0) return 0;
		return elapsed * (remaining / job.current);
	});
	let showDetail = $derived(job?.message && job.message !== phase);

	onMount(() => {
		const timer = setInterval(() => (now = Date.now()), 500);
		return () => clearInterval(timer);
	});
</script>

{#if jobId}
	<div class="job">
		<div class="row">
			<div class="phase" title={phase}>
				<span class="pulse"></span>
				<span class="phase-text">{phase}</span>
				{#if showDetail}<span class="detail" title={job?.message ?? ''}>{job?.message ?? ''}</span>{/if}
			</div>
			<div class="meta">
				{#if job?.total && job.total > 0}
					<span class="count tabular">{Math.round(job.current)} / {job.total}</span>
				{:else if job?.current}
					<span class="count tabular">{job.current}</span>
				{/if}
				{#if pct !== null}<span class="percent tabular">{Math.round(pct)}%</span>{/if}
				{#if job?.bytes != null}<span class="bytes tabular">{formatBytes(job.bytes)}</span>{/if}
				<span class="time tabular">{formatDuration(elapsed)} elapsed</span>
				<span class="time tabular" title="Estimated time remaining">
					{#if eta !== null}
						ETA {formatDuration(eta)}
					{:else if job?.total}
						ETA calculating…
					{:else}
						ETA estimating…
					{/if}
				</span>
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
		flex: 1 1 auto;
		overflow: hidden;
	}
	.phase-text {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		flex-shrink: 0;
		max-width: 45%;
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
		white-space: nowrap;
		min-width: 0;
	}

	.meta {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
		flex-wrap: wrap;
		justify-content: flex-end;
	}

	.bytes,
	.count,
	.time {
		font-size: var(--text-small);
		color: var(--text-2);
		white-space: nowrap;
	}

	.percent {
		font-size: var(--text-small);
		font-weight: 600;
		color: var(--accent);
		white-space: nowrap;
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
