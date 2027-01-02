<script lang="ts">
	import type { VideoAreaSelector } from 'video-area-selection';
	import { formatDuration } from '$lib/format';

	let {
		selector,
		startTimeMs,
		endTimeMs,
		duration
	}: {
		selector: VideoAreaSelector | null;
		startTimeMs: number | undefined;
		endTimeMs: number | undefined;
		duration: number;
	} = $props();

	let currentTime = $state(0);
	let timelineScrubber = $state<HTMLDivElement>();
	let isScrubbing = $state(false);

	// Time update unsubscribe function
	let unsubscribeTimeUpdate: (() => void) | null = null;

	// Helper to safely calculate percentage position
	function safePosition(timeSec: number | undefined, duration: number): number {
		if (timeSec === undefined || duration <= 0 || !Number.isFinite(duration)) return -1;
		const pct = (timeSec / duration) * 100;
		return Number.isFinite(pct) ? Math.min(100, Math.max(0, pct)) : -1;
	}

	// Calculate marker positions as percentages
	const startPosition = $derived(
		safePosition(startTimeMs !== undefined ? startTimeMs / 1000 : undefined, duration)
	);
	const endPosition = $derived(
		safePosition(endTimeMs !== undefined ? endTimeMs / 1000 : undefined, duration)
	);
	const playheadPosition = $derived(safePosition(currentTime, duration));
	const rangeLeft = $derived(
		startTimeMs !== undefined && endTimeMs !== undefined
			? safePosition(startTimeMs / 1000, duration)
			: -1
	);
	const rangeWidth = $derived(
		startTimeMs !== undefined &&
			endTimeMs !== undefined &&
			duration > 0 &&
			Number.isFinite(duration)
			? Math.min(100, Math.max(0, ((endTimeMs - startTimeMs) / 1000 / duration) * 100))
			: 0
	);

	// Set up timeline time update subscription
	$effect(() => {
		if (selector && timelineScrubber) {
			// Subscribe to time updates
			if (!unsubscribeTimeUpdate) {
				unsubscribeTimeUpdate = selector.onTimeUpdate((time: number) => {
					currentTime = time;
				});
			}
		}

		// Cleanup on unmount
		return () => {
			if (unsubscribeTimeUpdate) {
				unsubscribeTimeUpdate();
				unsubscribeTimeUpdate = null;
			}
		};
	});

	function handleScrubberClick(event: MouseEvent) {
		if (!selector || !timelineScrubber || duration <= 0) return;

		const rect = timelineScrubber.getBoundingClientRect();
		const clickX = event.clientX - rect.left;
		const percentage = Math.min(1, Math.max(0, clickX / rect.width));
		const newTime = percentage * duration;

		selector.setCurrentTime(newTime);
	}

	function handleMarkerClick(event: MouseEvent, time: number) {
		event.stopPropagation();
		if (selector) {
			selector.setCurrentTime(time);
		}
	}

	function handleMouseDown() {
		isScrubbing = true;
	}

	function handleMouseUp() {
		isScrubbing = false;
	}

	function handleMouseMove(event: MouseEvent) {
		if (isScrubbing) {
			handleScrubberClick(event);
		}
	}
</script>

{#if selector}
	<div class="timeline-controls">
		<!-- svelte-ignore a11y_click_events_have_key_events -->
		<div
			bind:this={timelineScrubber}
			class="timeline-scrubber"
			onclick={handleScrubberClick}
			onmousedown={handleMouseDown}
			onmouseup={handleMouseUp}
			onmousemove={handleMouseMove}
			onmouseleave={handleMouseUp}
			role="slider"
			tabindex="0"
			aria-label="Video timeline - click and drag to scrub"
			aria-valuemin="0"
			aria-valuemax={duration}
			aria-valuenow={currentTime}
		>
			<div class="timeline-background"></div>

			{#if playheadPosition >= 0}
				<div
					class="timeline-playhead"
					style="left: {Math.min(100, Math.max(0, playheadPosition))}%"
				></div>
			{/if}

			{#if startPosition >= 0 && endPosition >= 0 && rangeWidth > 0}
				<div
					class="timeline-selected-range"
					style="left: {Math.min(100, Math.max(0, rangeLeft))}%; width: {Math.min(
						100,
						Math.max(0, rangeWidth)
					)}%"
				></div>
			{/if}

			{#if startPosition >= 0}
				<span
					class="tl-flag in"
					style="left: {Math.min(100, Math.max(0, startPosition))}%"
					aria-hidden="true">IN</span
				>
				<button
					class="time-marker time-marker-start"
					style="left: {Math.min(100, Math.max(0, startPosition))}%"
					onclick={(e) => handleMarkerClick(e, startTimeMs! / 1000)}
					aria-label="Start time marker"
					type="button"
				></button>
			{/if}

			{#if endPosition >= 0}
				<span
					class="tl-flag out"
					style="left: {Math.min(100, Math.max(0, endPosition))}%"
					aria-hidden="true">OUT</span
				>
				<button
					class="time-marker time-marker-end"
					style="left: {Math.min(100, Math.max(0, endPosition))}%"
					onclick={(e) => handleMarkerClick(e, endTimeMs! / 1000)}
					aria-label="End time marker"
					type="button"
				></button>
			{/if}
		</div>
		<div class="tl-times" aria-hidden="true">
			<span>0:00</span>
			<span>{formatDuration(duration)}</span>
		</div>
	</div>
{/if}

<style>
	.timeline-controls {
		width: 100%;
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.timeline-scrubber {
		height: 22px;
		width: 100%;
		position: relative;
		cursor: pointer;
		background: var(--field);
		border: 1px solid var(--border);
		border-radius: 6px;
		outline: none;
	}

	.timeline-background {
		position: absolute;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		background: linear-gradient(to right, var(--border), var(--border));
		background-size: 10px 1px;
		background-repeat: repeat-x;
		opacity: 0.4;
		border-radius: 6px;
		pointer-events: none;
	}

	.timeline-playhead {
		position: absolute;
		top: -3px;
		bottom: -3px;
		width: 2px;
		background: var(--accent);
		transform: translateX(-50%);
		z-index: 10;
		cursor: pointer;
		pointer-events: none;
	}

	.timeline-selected-range {
		position: absolute;
		top: 0;
		bottom: 0;
		background: color-mix(in srgb, var(--green) 25%, transparent);
		border-left: 2px solid var(--green);
		border-right: 2px solid var(--red);
		border-radius: 4px;
		pointer-events: none;
		z-index: 5;
	}

	/* Text flags: IN/OUT are never color-only (§7.4). pointer-events: none so
	   they never block the marker buttons' click-to-seek. */
	.tl-flag {
		position: absolute;
		top: 3px;
		font-size: 10px;
		font-weight: 700;
		padding: 0 4px;
		border-radius: 3px;
		color: var(--on-accent);
		pointer-events: none;
		z-index: 7;
	}

	.tl-flag.in {
		background: var(--green);
		transform: translateX(4px);
	}

	.tl-flag.out {
		background: var(--red);
		transform: translateX(calc(-100% - 4px));
	}

	/* 24px-wide hit area over the 3px visual line (§7.4) */
	.time-marker {
		position: absolute;
		top: -3px;
		bottom: -3px;
		width: 24px;
		transform: translateX(-50%);
		z-index: 8;
		cursor: pointer;
		border: none;
		background: transparent;
		padding: 0;
		margin: 0;
	}

	.time-marker::after {
		content: '';
		position: absolute;
		left: 50%;
		top: 0;
		bottom: 0;
		width: 3px;
		transform: translateX(-50%);
		border-radius: 2px;
		background: var(--green);
	}

	.time-marker-end::after {
		background: var(--red);
	}

	.time-marker:hover::after {
		width: 5px;
	}

	.tl-times {
		display: flex;
		justify-content: space-between;
		color: var(--text-3);
		font-size: 11px;
		font-variant-numeric: tabular-nums;
	}
</style>
