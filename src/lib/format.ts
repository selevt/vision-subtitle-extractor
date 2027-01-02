import type { VideoAreaSelectionCoordinates } from 'video-area-selection';

/** 48.2 MB / 1.4 GB / 732 KB — for the file chip meta line. */
export function formatBytes(bytes: number): string {
	if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
	if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(1)} MB`;
	if (bytes >= 1e3) return `${Math.round(bytes / 1e3)} KB`;
	return `${bytes} B`;
}

/** 3:12 or 1:02:03 — for durations (file chip meta, timeline end label). */
export function formatDuration(seconds: number): string {
	if (!Number.isFinite(seconds) || seconds < 0) return '';
	const total = Math.round(seconds);
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const s = total % 60;
	return h > 0
		? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
		: `${m}:${String(s).padStart(2, '0')}`;
}

/** 1:31.57 — millisecond-precise m:ss.cc for the In/Out chips. */
export function formatPreciseTime(ms: number): string {
	const totalSeconds = ms / 1000;
	const m = Math.floor(totalSeconds / 60);
	const s = totalSeconds - m * 60;
	return `${m}:${s.toFixed(2).padStart(5, '0')}`;
}

/**
 * Human label for a region of interest, from normalized 0–1 fractions
 * (VideoAreaSelectionData.relative): "Lower band", "Top left region", …
 */
export function describeRoi(rel: VideoAreaSelectionCoordinates): string {
	const centerY = rel.top + rel.height / 2;
	const vertical = centerY < 1 / 3 ? 'Top' : centerY < 2 / 3 ? 'Middle' : 'Lower';
	if (rel.width >= 0.9) return `${vertical} band`;
	const centerX = rel.left + rel.width / 2;
	const horizontal = centerX < 1 / 3 ? 'left' : centerX > 2 / 3 ? 'right' : 'middle';
	return `${vertical} ${horizontal} region`;
}
