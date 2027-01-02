import { invoke } from '@tauri-apps/api/core';

/** Result of the app-shell `finalize_output` command (src-tauri/src/lib.rs). */
export interface FinalizeOutputResult {
	/** False when the backend wrote nothing (no subtitles detected). */
	wroteFile: boolean;
	/** Actual path written — may carry a -2 postfix, or be the temp path on
	 *  fallback. Null when nothing was written. */
	outputPath: string | null;
	/** The destination that was requested (named in fallback warnings). */
	intendedOutputPath: string;
	/** True when the copy to the intended destination failed and the temp copy
	 *  is the result. */
	usedFallback: boolean;
}

/**
 * Finalizes an extraction result. Output policy lives in the app shell so OCR
 * backends stay thin: resolves a unique destination name (never overwrites),
 * copies the temp output next to the video, and falls back to keeping the temp
 * copy when the copy fails. When desiredPath equals tempPath (auto-save off)
 * no copy happens.
 */
export function finalizeOutput(
	tempPath: string,
	desiredPath: string,
	videoPath: string
): Promise<FinalizeOutputResult> {
	return invoke<FinalizeOutputResult>('finalize_output', { tempPath, desiredPath, videoPath });
}
