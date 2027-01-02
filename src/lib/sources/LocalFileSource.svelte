<script lang="ts">
	import { open } from '@tauri-apps/plugin-dialog';
	import type { VideoFile } from '$lib/file-source';

	interface Props {
		isDragging?: boolean;
		onAcquired: (file: VideoFile) => void;
	}

	let { isDragging = false, onAcquired }: Props = $props();

	async function handleFileSelect() {
		const selected = await open({
			multiple: false,
			filters: [
				{
					name: 'Video',
					extensions: ['mp4', 'mov', 'avi', 'm4v', 'mkv']
				}
			]
		});

		if (selected) {
			const filePath = selected as string;
			const parts = filePath.split('/');
			onAcquired({ filePath, fileName: parts[parts.length - 1] });
		}
	}
</script>

<button type="button" class="dropzone {isDragging ? 'drag' : ''}" onclick={handleFileSelect}>
	<svg
		width="30"
		height="30"
		viewBox="0 0 24 24"
		fill="none"
		stroke="currentColor"
		stroke-width="1.5"
		aria-hidden="true"
	>
		<path d="M12 16V4m0 0l-4 4m4-4l4 4" />
		<path d="M4 15v3a2 2 0 002 2h12a2 2 0 002-2v-3" />
	</svg>
	<span class="big">Drop a video file here</span>
	<span>or click to browse — mp4, mov, mkv, avi, m4v</span>
</button>

<style>
	.dropzone {
		border: 2px dashed var(--border);
		border-radius: var(--radius);
		padding: 28px;
		text-align: center;
		color: var(--text-2);
		cursor: pointer;
		transition: all 0.15s;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 6px;
		width: 100%;
		font: inherit;
		background: transparent;
	}

	.dropzone:hover,
	.dropzone.drag {
		border-color: var(--accent);
		color: var(--text);
		background: color-mix(in srgb, var(--accent) 8%, transparent);
	}

	.dropzone .big {
		font-size: 15px;
		font-weight: 500;
		color: var(--text);
	}

	.dropzone svg {
		opacity: 0.7;
	}
</style>
