<script lang="ts">
	let {
		progress,
		framesProcessed,
		totalFrames,
		elapsedMs
	}: {
		progress: number;
		framesProcessed: number;
		totalFrames: number;
		elapsedMs: number;
	} = $props();

	// ETA derived from elapsed time and progress fraction (§5.2 step 4).
	// Null until enough progress exists to make an estimate meaningful.
	const etaMs = $derived(
		progress > 0.01 && elapsedMs > 0
			? (elapsedMs / Math.max(progress, 0.01)) * (1 - progress)
			: null
	);

	function formatElapsed(ms: number): string {
		const totalSeconds = Math.floor(ms / 1000);
		const hours = Math.floor(totalSeconds / 3600);
		const minutes = Math.floor((totalSeconds % 3600) / 60);
		const seconds = totalSeconds % 60;
		return `${hours.toString().padStart(2, '0')}:${minutes
			.toString()
			.padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`;
	}

	function formatEta(ms: number): string {
		const totalSeconds = Math.round(ms / 1000);
		const hours = Math.floor(totalSeconds / 3600);
		const minutes = Math.floor((totalSeconds % 3600) / 60);
		const seconds = totalSeconds % 60;
		return hours > 0
			? `${hours}:${minutes.toString().padStart(2, '0')}:${seconds.toString().padStart(2, '0')}`
			: `${minutes}:${seconds.toString().padStart(2, '0')}`;
	}
</script>

<div class="progress-wrap">
	<div class="progress-top">
		<span>
			Extracting… frame {framesProcessed}{totalFrames > 0 ? ` / ${totalFrames}` : ''} · {formatElapsed(
				elapsedMs
			)} elapsed
		</span>
		<span>
			{Math.round(progress * 100)}%{#if etaMs !== null}
				· about {formatEta(etaMs)} left{/if}
		</span>
	</div>
	<div
		class="progress-track"
		role="progressbar"
		aria-valuemin="0"
		aria-valuemax="100"
		aria-valuenow={Math.round(progress * 100)}
		aria-label="Extraction progress"
	>
		<div class="progress-fill" style="width: {Math.round(progress * 100)}%"></div>
	</div>
</div>

<style>
	.progress-wrap {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.progress-top {
		display: flex;
		justify-content: space-between;
		gap: 12px;
		font-size: 12px;
		color: var(--text-2);
		font-variant-numeric: tabular-nums;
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
</style>
