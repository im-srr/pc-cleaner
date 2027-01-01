<script lang="ts">
	interface Props {
		checked?: boolean;
		onChange?: (value: boolean) => void;
		label?: string;
		disabled?: boolean;
	}

	let { checked = $bindable(false), onChange, label = '', disabled = false }: Props = $props();
	let squishing = $state(false);
	let squishTimer: ReturnType<typeof setTimeout> | undefined;

	function toggle() {
		if (disabled) return;
		checked = !checked;
		onChange?.(checked);
		squishing = false;
		queueMicrotask(() => {
			squishing = true;
			clearTimeout(squishTimer);
			squishTimer = setTimeout(() => {
				squishing = false;
			}, 450);
		});
	}
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	class={`switch${checked ? ' on' : ''}${squishing ? ' is-squishing' : ''}`}
	{disabled}
	onclick={toggle}
>
	<span class="thumb"></span>
</button>

<style>
	.switch {
		position: relative;
		width: 46px;
		height: 26px;
		border-radius: var(--radius-pill);
		background: var(--toggle-off, var(--surface-3));
		box-shadow:
			inset 0 1px 3px rgba(22, 16, 74, 0.18),
			inset 0 0 0 1px var(--hairline);
		flex-shrink: 0;
		transition:
			background-color var(--dur-base) var(--ease-out),
			box-shadow var(--dur-base) var(--ease-out);
		touch-action: manipulation;
	}

	.switch::before {
		content: '';
		position: absolute;
		inset: -9px;
	}

	.switch.on {
		background: var(--accent);
		box-shadow:
			inset 0 1px 3px rgba(20, 10, 95, 0.22),
			0 6px 16px -6px var(--accent-glow);
	}

	.switch:disabled {
		opacity: 0.5;
	}

	.thumb {
		position: absolute;
		top: 3px;
		left: 3px;
		width: 20px;
		height: 20px;
		border-radius: 50%;
		background: #fff;
		box-shadow: 0 3px 8px rgba(28, 18, 95, 0.28);
		translate: 0 0;
		transition:
			translate 0.42s cubic-bezier(0.26, 1.38, 0.46, 1),
			scale 0.22s cubic-bezier(0.2, 0.9, 0.2, 1);
	}

	.switch.on .thumb {
		translate: 20px 0;
	}

	.switch:active:not(:disabled) .thumb {
		scale: 1.2 0.8;
	}

	.switch.is-squishing:not(:disabled) {
		animation: sqTrack 0.42s cubic-bezier(0.2, 0.8, 0.2, 1);
	}

	.switch.is-squishing:not(:disabled) .thumb {
		animation: sqThumb 0.42s cubic-bezier(0.2, 0.8, 0.2, 1);
	}

	@keyframes sqTrack {
		0% {
			scale: 1 1;
		}
		32% {
			scale: 0.88 1.1;
		}
		68% {
			scale: 1.05 0.96;
		}
		100% {
			scale: 1 1;
		}
	}

	@keyframes sqThumb {
		0% {
			scale: 1 1;
		}
		30% {
			scale: 1.28 0.78;
		}
		66% {
			scale: 0.94 1.04;
		}
		100% {
			scale: 1 1;
		}
	}
</style>
