<script lang="ts">
	import { onMount } from 'svelte';
	import PageHeader from '../ui/PageHeader.svelte';
	import Button from '../ui/Button.svelte';
	import Card from '../ui/Card.svelte';
	import Badge from '../ui/Badge.svelte';
	import Icon from '../ui/Icon.svelte';
	import EmptyState from '../ui/EmptyState.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import SegmentedControl from '../ui/SegmentedControl.svelte';
	import {
		adminStatus,
		applyTweak,
		listTweaks,
		revertAllTweaks,
		revertTweak,
		setPowerPlan,
	} from '../api';
	import { toasts } from '../stores/toasts.svelte';
	import type { TweakItem, TweakRisk } from '../types';

	type PowerPlan = 'balanced' | 'high_performance' | 'power_saver';

	type PendingAction =
		| { kind: 'apply'; item: TweakItem }
		| { kind: 'revert'; item: TweakItem }
		| { kind: 'plan'; item: TweakItem; plan: PowerPlan }
		| { kind: 'revertAll' };

	const PLAN_OPTIONS: { value: PowerPlan; label: string }[] = [
		{ value: 'balanced', label: 'Balanced' },
		{ value: 'high_performance', label: 'High performance' },
		{ value: 'power_saver', label: 'Power saver' },
	];

	const RISK_LABELS: Record<TweakRisk, string> = {
		safe: 'Safe',
		caution: 'Caution',
		admin: 'Admin',
	};

	const CATEGORY_ICONS: Record<string, string> = {
		'Power & visuals': 'performance',
		'Privacy & telemetry': 'shield',
		Services: 'cpu',
	};

	let tweaks = $state<TweakItem[]>([]);
	let loading = $state(false);
	let busyId = $state<string | null>(null);
	let busyAll = $state(false);
	let isAdmin = $state(false);
	let pending = $state<PendingAction | null>(null);
	let planNonce = $state(0);

	let groups = $derived.by(() => {
		const map = new Map<string, TweakItem[]>();
		for (const item of tweaks) {
			const list = map.get(item.category) ?? [];
			list.push(item);
			map.set(item.category, list);
		}
		return [...map.entries()].map(([category, items]) => ({ category, items }));
	});
	let appliedCount = $derived(tweaks.filter((t) => t.applied).length);
	let adminNeededCount = $derived(
		isAdmin ? 0 : tweaks.filter((t) => t.requiresAdmin).length,
	);
	let pendingDanger = $derived(
		pending !== null &&
			(pending.kind === 'revert' ||
				pending.kind === 'revertAll' ||
				(pending.kind === 'apply' && pending.item.risk !== 'safe') ||
				(pending.kind === 'plan' && pending.item.risk !== 'safe')),
	);

	onMount(() => {
		adminStatus()
			.then((v) => (isAdmin = v))
			.catch(() => {});
		load();
	});

	async function load() {
		loading = true;
		try {
			tweaks = await listTweaks();
			planNonce += 1;
		} catch (e) {
			toasts.error('Could not load tweaks', String(e));
		} finally {
			loading = false;
		}
	}

	function planFromItem(item: TweakItem): PowerPlan | undefined {
		switch (item.currentValue) {
			case 'Balanced':
				return 'balanced';
			case 'High performance':
				return 'high_performance';
			case 'Power saver':
				return 'power_saver';
			default:
				return undefined;
		}
	}

	function planLabel(plan: PowerPlan): string {
		return PLAN_OPTIONS.find((option) => option.value === plan)?.label ?? plan;
	}

	function requireAdmin(item: TweakItem): boolean {
		if (item.requiresAdmin && !isAdmin) {
			toasts.warning(
				'Administrator rights required',
				`"${item.title}" needs administrator rights. Restart Revive PC Cleaner as administrator and try again.`,
			);
			return false;
		}
		return true;
	}

	function requestApply(item: TweakItem) {
		if (busyId !== null || busyAll || item.id === 'power-plan') return;
		if (!requireAdmin(item)) return;
		pending = { kind: 'apply', item };
	}

	function requestRevert(item: TweakItem) {
		if (busyId !== null || busyAll) return;
		if (!requireAdmin(item)) return;
		pending = { kind: 'revert', item };
	}

	function requestPlan(item: TweakItem, plan: PowerPlan) {
		if (busyId !== null || busyAll) {
			planNonce += 1;
			return;
		}
		if (!requireAdmin(item)) {
			planNonce += 1;
			return;
		}
		if (plan === planFromItem(item)) {
			planNonce += 1;
			return;
		}
		pending = { kind: 'plan', item, plan };
	}

	function requestRevertAll() {
		if (busyId !== null || busyAll || appliedCount === 0) return;
		pending = { kind: 'revertAll' };
	}

	function cancelPending() {
		if (pending?.kind === 'plan') planNonce += 1;
		pending = null;
	}

	function pendingTitle(action: PendingAction | null): string {
		if (!action) return '';
		switch (action.kind) {
			case 'apply':
				return `Apply "${action.item.title}"?`;
			case 'revert':
				return `Revert "${action.item.title}"?`;
			case 'plan':
				return `Switch to ${planLabel(action.plan)}?`;
			case 'revertAll':
				return 'Restore all applied tweaks?';
		}
	}

	function pendingMessage(action: PendingAction | null): string {
		if (!action) return '';
		switch (action.kind) {
			case 'apply':
				return `${action.item.description} Current setting: ${action.item.currentValue}. Revive PC Cleaner saves the current setting first so you can revert later.`;
			case 'revert':
				return `Undo "${action.item.title}" and restore its saved original setting (or the Windows default when no saved state exists). Current setting: ${action.item.currentValue}.`;
			case 'plan':
				return `Change the active power plan from "${action.item.currentValue}" to "${planLabel(action.plan)}". The previous plan is saved so Revert can switch back.`;
			case 'revertAll':
				return 'Restore every applied tweak to its saved original setting (or the Windows default where no saved state exists). Some changes may need a sign-out or restart to fully apply.';
		}
	}

	function pendingConfirmLabel(action: PendingAction | null): string {
		if (!action) return 'Confirm';
		switch (action.kind) {
			case 'apply':
				return 'Apply tweak';
			case 'revert':
				return 'Revert tweak';
			case 'plan':
				return 'Switch plan';
			case 'revertAll':
				return 'Restore all';
		}
	}

	async function confirmPending() {
		const action = pending;
		pending = null;
		if (!action) return;

		if (action.kind === 'revertAll') {
			busyAll = true;
			try {
				await revertAllTweaks();
				toasts.success(
					'Tweaks restored',
					'Applied tweaks were returned to their original settings.',
				);
				await load();
			} catch (e) {
				toasts.error('Could not restore tweaks', String(e));
				await load();
			} finally {
				busyAll = false;
				planNonce += 1;
			}
			return;
		}

		const id = action.item.id;
		busyId = id;
		try {
			if (action.kind === 'apply') {
				await applyTweak(id);
				toasts.success(
					'Tweak applied',
					`${action.item.title} is now active. You can revert it at any time.`,
				);
			} else if (action.kind === 'revert') {
				await revertTweak(id);
				toasts.success(
					'Tweak reverted',
					`${action.item.title} was restored to its original setting.`,
				);
			} else {
				await setPowerPlan(action.plan);
				toasts.success(
					'Power plan changed',
					`Active power plan set to ${planLabel(action.plan)}.`,
				);
			}
			await load();
		} catch (e) {
			const title =
				action.kind === 'plan'
					? 'Could not change power plan'
					: action.kind === 'apply'
						? 'Could not apply tweak'
						: 'Could not revert tweak';
			toasts.error(title, String(e));
			await load();
		} finally {
			busyId = null;
			planNonce += 1;
		}
	}
</script>

<PageHeader
	title="Tweaks"
	subtitle="A curated set of Windows settings for lower-end PCs. Every change uses native Windows APIs or the registry, saves its original state first, and can be reverted."
>
	<Button
		variant="secondary"
		icon="refresh"
		loading={loading}
		disabled={busyAll || busyId !== null}
		onclick={load}
	>
		Refresh
	</Button>
	<Button
		variant="secondary"
		icon="restore"
		loading={busyAll}
		disabled={loading || appliedCount === 0 || busyId !== null}
		onclick={requestRevertAll}
	>
		Restore all
	</Button>
</PageHeader>

<div class="summary-row">
	<Badge variant="info">{appliedCount} applied</Badge>
	<Badge variant="neutral">{tweaks.length} available</Badge>
	{#if adminNeededCount > 0}
		<span class="admin-hint">
			<Icon name="shield" size={14} />
			{adminNeededCount} tweak{adminNeededCount === 1 ? '' : 's'} need administrator rights
		</span>
	{/if}
</div>

{#if loading && tweaks.length === 0}
	<Card>
		<div class="loading"><span class="spinner"></span> Reading Windows settings…</div>
	</Card>
{:else if tweaks.length === 0}
	<Card>
		<EmptyState
			icon="zap"
			title="No tweaks available"
			description="Revive PC Cleaner could not read the curated tweak list on this system."
		/>
	</Card>
{:else}
	{#each groups as group (group.category)}
		<section class="category">
			<div class="category-head">
				<span class="category-icon">
					<Icon name={CATEGORY_ICONS[group.category] ?? 'zap'} size={16} />
				</span>
				<h2>{group.category}</h2>
				<Badge variant="neutral">{group.items.length}</Badge>
			</div>
			<Card padding="none">
				<div class="list">
					{#each group.items as item (item.id)}
						<div class="row">
							<span class={`tweak-icon risk-${item.risk}`}>
								<Icon name={CATEGORY_ICONS[group.category] ?? 'zap'} size={17} />
							</span>
							<div class="info">
								<div class="title-line">
									<span class="name">{item.title}</span>
									<Badge variant={item.risk}>{RISK_LABELS[item.risk]}</Badge>
									{#if item.requiresAdmin && item.risk !== 'admin'}
										<Badge variant="admin" icon="shield">Admin required</Badge>
									{/if}
									{#if item.applied}
										<Badge variant="info" icon="check">Applied</Badge>
									{:else}
										<Badge variant="neutral">Not applied</Badge>
									{/if}
								</div>
								<p class="description">{item.description}</p>
								<div class="meta">
									<span class="meta-item">
										<span class="meta-label">Current:</span>
										{item.currentValue}
									</span>
									{#if item.detail}
										<span class="meta-detail">
											<Icon name="info" size={12} />
											<span>{item.detail}</span>
										</span>
									{/if}
								</div>
							</div>
							<div class="actions">
								{#if item.id === 'power-plan'}
									{#key `${item.id}:${item.currentValue}:${planNonce}`}
										<div class="plan-control">
											<SegmentedControl
												options={PLAN_OPTIONS}
												value={planFromItem(item)}
												size="sm"
												onChange={(plan) => requestPlan(item, plan)}
											/>
										</div>
									{/key}
									{#if item.applied}
										<Button
											variant="secondary"
											size="sm"
											icon="restore"
											loading={busyId === item.id}
											disabled={busyId !== null || busyAll}
											onclick={() => requestRevert(item)}
										>
											Revert
										</Button>
									{/if}
								{:else if item.applied}
									<Button
										variant="secondary"
										size="sm"
										icon="restore"
										loading={busyId === item.id}
										disabled={busyId !== null || busyAll}
										onclick={() => requestRevert(item)}
									>
										Revert
									</Button>
								{:else}
									<Button
										variant="primary"
										size="sm"
										icon="check"
										loading={busyId === item.id}
										disabled={busyId !== null || busyAll}
										onclick={() => requestApply(item)}
									>
										Apply
									</Button>
								{/if}
							</div>
						</div>
					{/each}
				</div>
			</Card>
		</section>
	{/each}
{/if}

<Dialog
	open={pending !== null}
	title={pendingTitle(pending)}
	message={pendingMessage(pending)}
	confirmLabel={pendingConfirmLabel(pending)}
	danger={pendingDanger}
	onCancel={cancelPending}
	onConfirm={confirmPending}
/>

<style>
	.summary-row {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		margin-bottom: var(--space-4);
	}

	.admin-hint {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: var(--text-small);
		color: var(--warning);
	}

	.category {
		margin-bottom: var(--space-6);
	}

	.category:last-child {
		margin-bottom: 0;
	}

	.category-head {
		display: flex;
		align-items: center;
		gap: 8px;
		margin-bottom: var(--space-2);
		padding: 0 2px;
	}

	.category-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 26px;
		height: 26px;
		border-radius: 8px;
		background: var(--accent-soft);
		color: var(--accent);
		flex-shrink: 0;
	}

	.category-head h2 {
		font-size: var(--text-lead);
		font-weight: 600;
		letter-spacing: -0.01em;
	}

	.list {
		display: flex;
		flex-direction: column;
	}

	.row {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 14px 18px;
		border-bottom: 1px solid var(--hairline);
		transition: background-color var(--dur-fast) var(--ease-out);
	}

	.row:last-child {
		border-bottom: none;
	}

	.row:hover {
		background: var(--surface-hover);
	}

	.tweak-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 34px;
		height: 34px;
		border-radius: 10px;
		flex-shrink: 0;
		margin-top: 1px;
		background: var(--accent-soft);
		color: var(--accent);
	}

	.tweak-icon.risk-caution {
		background: var(--warning-soft);
		color: var(--warning);
	}

	.tweak-icon.risk-admin {
		background: var(--accent-soft);
		color: var(--accent-strong);
	}

	.info {
		flex: 1;
		min-width: 0;
	}

	.title-line {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
	}

	.name {
		font-size: var(--text-body-sm);
		font-weight: 600;
	}

	.description {
		margin-top: 3px;
		font-size: var(--text-body-sm);
		color: var(--text-2);
		line-height: 1.5;
		max-width: 78ch;
	}

	.meta {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 4px 12px;
		margin-top: 5px;
		font-size: var(--text-caption);
		color: var(--text-3);
		line-height: 1.45;
	}

	.meta-item {
		white-space: nowrap;
		color: var(--text-2);
	}

	.meta-label {
		color: var(--text-3);
	}

	.meta-detail {
		display: inline-flex;
		align-items: flex-start;
		gap: 4px;
		min-width: 0;
	}

	.meta-detail :global(svg) {
		margin-top: 1px;
		flex-shrink: 0;
	}

	.actions {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 8px;
		flex-shrink: 0;
		padding-top: 2px;
	}

	.plan-control {
		max-width: 100%;
		overflow-x: auto;
	}

	.loading {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 40px;
		color: var(--text-2);
		font-size: var(--text-body-sm);
	}

	.spinner {
		width: 16px;
		height: 16px;
		border-radius: 50%;
		border: 2px solid var(--hairline-strong);
		border-top-color: var(--accent);
		animation: spin 0.9s linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (max-width: 980px) {
		.row {
			flex-wrap: wrap;
		}

		.actions {
			width: 100%;
			align-items: flex-start;
			padding-left: 46px;
		}
	}
</style>
