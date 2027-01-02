<script lang="ts">
	import 'video-area-selection/css';
	import { onMount } from 'svelte';
	import {
		VideoAreaSelector,
		type VideoAreaSelectionData,
		type VideoAreaSelection
	} from 'video-area-selection';
	import { applyTemplate } from 'video-area-selection/format';
	import type { RoiData } from '$lib/profiles';
	import { describeRoi, formatPreciseTime } from '$lib/format';
	import VideoTimelineControls from './VideoTimelineControls.svelte';

	let {
		video,
		template,
		onChange: onChangeCallback,
		initialSelection,
		canRoi,
		startTimeMs,
		endTimeMs,
		onStartTimeChange,
		onEndTimeChange,
		onDurationChange
	}: {
		video: string;
		template?: string;
		onChange: (data: RoiData | undefined) => void;
		initialSelection?: RoiData;
		canRoi?: boolean;
		startTimeMs: number | undefined;
		endTimeMs: number | undefined;
		onStartTimeChange?: (value: number | undefined) => void;
		onEndTimeChange?: (value: number | undefined) => void;
		onDurationChange?: (duration: number) => void;
	} = $props();

	let videoElement: HTMLVideoElement;
	let selectorInstance = $state<VideoAreaSelector | null>(null);

	let enabled = $state(false);

	let selection = $state<RoiData | undefined>(initialSelection);
	let videoDuration = $state(0);
	// Signature of the last selection applied via the effect below
	let lastApplied = '';
	// True while a selection is applied programmatically (initialSelection /
	// profile load). The library re-quantizes coordinates to the display pixel
	// grid and the current video dimensions, so its echo differs from the stored
	// value; writing it back would mark loaded profiles as modified.
	let applyingSelection = false;

	// Minimap + human label are drawn from normalized 0–1 fractions, not the
	// pixel coordinates in `absolute` (§8).
	const roiRelative = $derived(selection?.selectionData?.relative);

	// Handle selection changes from the selector
	function handleSelectorChange(selectionData: VideoAreaSelectionData) {
		selection = {
			formatted: template ? applyTemplate(template, selectionData) : undefined,
			selectionData
		};
		// Echo-loop guard: when the parent echoes this change back through the
		// initialSelection prop, the effect below skips because the signature matches.
		lastApplied = JSON.stringify(selectionData.absolute);
		// Only propagate user edits. Programmatic applies (profile load) must not
		// rewrite the stored ROI with the library's re-quantized echo.
		if (!applyingSelection) onChangeCallback(selection);
	}

	const setEnabled = (value: boolean) => {
		enabled = value;
		if (value && selectorInstance) {
			selectorInstance.enable();
		} else if (selectorInstance) {
			selectorInstance.disable();
		}
	};

	function setStartToCurrentTime() {
		if (videoElement && onStartTimeChange) {
			onStartTimeChange(videoElement.currentTime * 1000);
		}
	}

	function setEndToCurrentTime() {
		if (videoElement && onEndTimeChange) {
			onEndTimeChange(videoElement.currentTime * 1000);
		}
	}

	function clearTimes() {
		if (onStartTimeChange) onStartTimeChange(undefined);
		if (onEndTimeChange) onEndTimeChange(undefined);
	}

	const resetSelection = () => {
		selection = undefined;
		onChangeCallback(undefined);
		if (selectorInstance) {
			selectorInstance.clearSelection();
		}
	};

	// Validate and reset times that exceed video duration
	$effect(() => {
		if (videoDuration > 0 && videoDuration !== Infinity) {
			const maxTimeMs = videoDuration * 1000;
			if (startTimeMs !== undefined && startTimeMs > maxTimeMs && onStartTimeChange) {
				onStartTimeChange(undefined);
			}
			if (endTimeMs !== undefined && endTimeMs > maxTimeMs && onEndTimeChange) {
				onEndTimeChange(undefined);
			}
		}
	});

	// Create selector in onMount (component only mounts when filePath is set)
	onMount(() => {
		if (videoElement) {
			selectorInstance = new VideoAreaSelector({
				videoElement: videoElement,
				onChange: handleSelectorChange
			});

			// Set up duration tracking
			const updateDuration = () => {
				if (videoElement.duration && !isNaN(videoElement.duration)) {
					videoDuration = videoElement.duration;
					onDurationChange?.(videoElement.duration);
				}
			};

			videoElement.addEventListener('loadedmetadata', updateDuration);
			videoElement.addEventListener('durationchange', updateDuration);
			updateDuration();
		}

		return () => {
			if (selectorInstance) {
				selectorInstance.disable();
				selectorInstance.destroy();
				selectorInstance = null;
			}
		};
	});

	// Apply initialSelection whenever it changes (not only on mount), so a
	// profile loaded mid-session redraws the selection rectangle.
	$effect(() => {
		if (!selectorInstance) return;
		const signature = JSON.stringify(initialSelection?.selectionData?.absolute);
		if (signature === lastApplied) return;
		lastApplied = signature;
		if (initialSelection?.selectionData?.absolute) {
			selection = initialSelection;
			selectorInstance
				.ready()
				.then(() => {
					if (selectorInstance && initialSelection?.selectionData?.absolute) {
						applyingSelection = true;
						try {
							selectorInstance.setSelection(
								initialSelection.selectionData.absolute as VideoAreaSelection
							);
						} finally {
							applyingSelection = false;
						}
					}
				})
				.catch(console.error);
		} else if (selection) {
			selection = undefined;
			selectorInstance.clearSelection();
		}
	});
</script>

<div class="vas-root">
	<div class="video-container">
		<!-- svelte-ignore a11y_media_has_caption -->
		<video bind:this={videoElement} controls={!enabled} src={video}></video>
	</div>

	{#if selectorInstance}
		<VideoTimelineControls
			selector={selectorInstance}
			{startTimeMs}
			{endTimeMs}
			duration={videoDuration}
		/>

		<div class="time-chips">
			{#if startTimeMs !== undefined}
				<span class="chip in"><span class="k">In</span><b>{formatPreciseTime(startTimeMs)}</b></span
				>
			{/if}
			{#if endTimeMs !== undefined}
				<span class="chip out"><span class="k">Out</span><b>{formatPreciseTime(endTimeMs)}</b></span
				>
			{/if}
			<button
				type="button"
				class="btn"
				onclick={setStartToCurrentTime}
				title="Set In to the current playhead position">Set In to playhead</button
			>
			<button
				type="button"
				class="btn"
				onclick={setEndToCurrentTime}
				title="Set Out to the current playhead position">Set Out</button
			>
			{#if startTimeMs !== undefined || endTimeMs !== undefined}
				<button type="button" class="btn ghost" onclick={clearTimes}>Clear range</button>
			{/if}
		</div>
	{/if}

	{#if canRoi}
		<div class="roi-row">
			{#if roiRelative}
				<div class="roi-minimap" title={selection?.formatted ?? ''} aria-hidden="true">
					<div
						class="roi-minimap-box"
						style="left: {roiRelative.left * 100}%; top: {roiRelative.top *
							100}%; width: {roiRelative.width * 100}%; height: {roiRelative.height * 100}%;"
					></div>
				</div>
				<div class="roi-label">
					<div class="roi-title">
						{describeRoi(roiRelative)}
						<span class="field-hint">
							· {Math.round(roiRelative.width * 100)}% × {Math.round(roiRelative.height * 100)}% of
							frame</span
						>
					</div>
					<div class="field-hint">Only this area is scanned — much faster</div>
				</div>
			{:else}
				<div class="roi-label">
					<div class="field-hint">Full frame is scanned — select a region to speed things up.</div>
				</div>
			{/if}
			<button
				type="button"
				class="btn"
				onclick={() => setEnabled(!enabled)}
				title="Play the video to find a frame with subtitles, click Edit, drag on the video to select the region, then click Done"
			>
				{enabled ? 'Done' : 'Edit'}
			</button>
			{#if selection}
				<button type="button" class="btn ghost" onclick={resetSelection}>Clear region</button>
			{/if}
		</div>
	{/if}
</div>

<style>
	.vas-root {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.video-container {
		max-width: 100%;
	}

	video {
		max-width: 100%;
		border: 1px solid var(--border);
		border-radius: 10px;
		box-shadow: var(--shadow);
		display: block;
	}

	.roi-row {
		display: flex;
		align-items: center;
		gap: 12px;
	}

	.roi-minimap {
		width: 64px;
		height: 36px;
		border-radius: 6px;
		flex-shrink: 0;
		border: 1px solid var(--border);
		position: relative;
		overflow: hidden;
		background: var(--field);
	}

	.roi-minimap-box {
		position: absolute;
		border: 1.5px solid var(--orange);
		border-radius: 2px;
		box-sizing: border-box;
	}

	.roi-label {
		flex: 1;
		min-width: 0;
	}

	.roi-title {
		font-weight: 500;
	}
</style>
