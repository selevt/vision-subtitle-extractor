<script lang="ts">
	import type { VideoFile } from '$lib/file-source';
	import { downloadYouTubeVideo, type DownloadProgress } from '$lib/sources/youtube';
	import { prefersReducedMotion } from 'svelte/motion';
	import { slide } from 'svelte/transition';

	interface Props {
		onAcquired: (file: VideoFile) => void;
	}

	let { onAcquired }: Props = $props();

	// Conditional blocks slide open/closed instead of jumping the layout
	const slideParams = $derived({ duration: prefersReducedMotion.current ? 0 : 200 });

	let url = $state('');
	let isDownloading = $state(false);
	let progressFraction = $state(0);
	let status = $state('');
	let error = $state('');

	async function handleDownload() {
		if (!url.trim()) {
			error = 'Please enter a YouTube URL';
			return;
		}

		isDownloading = true;
		progressFraction = 0;
		status = 'Starting download...';
		error = '';

		try {
			const file = await downloadYouTubeVideo(url, (p: DownloadProgress) => {
				progressFraction = p.progressFraction;
				status = p.status;
			});
			onAcquired(file);
			url = '';
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			isDownloading = false;
		}
	}
</script>

<div class="youtube-source">
	<div class="url-row">
		<input
			type="url"
			bind:value={url}
			placeholder="https://www.youtube.com/watch?v=..."
			disabled={isDownloading}
			onkeydown={(e) => e.key === 'Enter' && !isDownloading && handleDownload()}
			aria-label="YouTube URL"
		/>
		<button type="button" class="btn" onclick={handleDownload} disabled={isDownloading}>
			{isDownloading ? 'Downloading…' : 'Download'}
		</button>
	</div>

	{#if isDownloading || progressFraction > 0}
		<div class="progress-section" transition:slide={slideParams}>
			<div class="progress-track">
				<div class="progress-fill" style="width: {Math.round(progressFraction * 100)}%"></div>
			</div>
			<div class="progress-info">
				<span>{status}</span>
				<span>{Math.round(progressFraction * 100)}%</span>
			</div>
		</div>
	{/if}

	{#if error}
		<p class="error-text" transition:slide={slideParams}>{error}</p>
	{/if}
</div>

<style>
	.youtube-source {
		width: 100%;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.url-row {
		display: flex;
		gap: 8px;
	}

	.url-row input {
		flex: 1;
		min-width: 0;
	}

	.url-row input:disabled {
		opacity: 0.5;
	}

	.progress-section {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.progress-track {
		height: 8px;
		border-radius: 4px;
		background: var(--field);
		border: 1px solid var(--border);
		overflow: hidden;
	}

	.progress-fill {
		height: 100%;
		background: var(--accent);
		border-radius: 4px;
		transition: width 0.3s;
	}

	.progress-info {
		display: flex;
		justify-content: space-between;
		gap: 12px;
		font-size: 12px;
		color: var(--text-2);
		font-variant-numeric: tabular-nums;
	}

	.error-text {
		color: var(--red);
		font-size: 12px;
		margin: 0;
	}
</style>
