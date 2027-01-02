<script lang="ts">
	import Progress from './Progress.svelte';
	import {
		Capability,
		hasCapability,
		type Backend,
		type ExtractResult,
		type RecognitionLevel,
		type Substitution,
		type SupportedLanguage
	} from '$lib/backend-common';
	import macBackend from '$lib/mac-cli';
	import { tempDir } from '@tauri-apps/api/path';
	import { save } from '@tauri-apps/plugin-dialog';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { copyFile, stat } from '@tauri-apps/plugin-fs';
	import { revealItemInDir } from '@tauri-apps/plugin-opener';
	import { useLocalStorage } from '$lib/useLocalStorage.svelte';
	import VideoAreaSelector from './VideoAreaSelector.svelte';
	import Substitutions from './Substitutions.svelte';
	import Profiles from './Profiles.svelte';
	import { getAvailableSources } from '$lib/sources';
	import type { FileSource, VideoFile } from '$lib/file-source';
	import { settingsEqual, type Profile, type ProfileSettings, type RoiData } from '$lib/profiles';
	import { describeRoi, formatBytes, formatDuration } from '$lib/format';
	import { finalizeOutput, type FinalizeOutputResult } from '$lib/output';
	import { viewTransitionsSupported, withViewTransition } from '$lib/viewTransition';
	import { prefersReducedMotion } from 'svelte/motion';
	import { fade, slide } from 'svelte/transition';

	import { convertFileSrc } from '@tauri-apps/api/core';

	import './base.css';

	const backend: Backend = macBackend;

	let filePath = $state('');
	let fileName = $state('');
	let fileSize = $state<number | null>(null);
	let videoDuration = $state(0);
	const DEFAULT_INTERVAL_MS = 1000;
	const DEFAULT_ROI = undefined;
	const INTERVAL_MIN = 100;
	const INTERVAL_MAX = 2000;

	const intervalMsStore = useLocalStorage<number>('intervalMs', DEFAULT_INTERVAL_MS);
	const roiStore = useLocalStorage<RoiData | undefined>('roi', DEFAULT_ROI, 'json');
	const selectedLanguageStore = useLocalStorage<string | undefined>('selectedLanguage', undefined);
	const recognitionLevelStore = useLocalStorage<RecognitionLevel>('recognitionLevel', 'accurate');
	const substitutionsStore = useLocalStorage<Substitution[]>('substitutions', [], 'json');
	const forwardFactorStore = useLocalStorage<number>('forwardFactor', 1);
	// 'number' type mandatory: with an undefined initial the hook would otherwise
	// load persisted values as raw strings, breaking the JSON comparison in
	// settingsEqual (spurious profile-modified '*').
	const startTimeMsStore = useLocalStorage<number | undefined>('startTimeMs', undefined, 'number');
	const endTimeMsStore = useLocalStorage<number | undefined>('endTimeMs', undefined, 'number');
	const profilesStore = useLocalStorage<Profile[]>('profiles', [], 'json');
	const activeProfileStore = useLocalStorage<string | undefined>('activeProfile', undefined);
	// Own key, not part of ProfileSettings (invariant 3). 'json' type mandatory
	// so the boolean reads back as a boolean, not the string "false" (invariant 8).
	const autoSaveStore = useLocalStorage<boolean>('autoSave', true, 'json');
	// Remembered non-1 forward factor so the "Skip duplicates" switch can restore it
	const lastForwardFactorStore = useLocalStorage<number>('lastForwardFactor', 3);
	let supportedLanguages = $state<SupportedLanguage[]>([]);
	let accurateLanguages = $state<SupportedLanguage[]>([]);
	let fastLanguages = $state<SupportedLanguage[]>([]);

	let isDragging = $state(false);
	let inProgress = $state(false);

	let availableSources = $state<FileSource[]>([]);
	let activeSourceId = $state('local');

	const activeSource = $derived(
		availableSources.find((s) => s.id === activeSourceId) ?? availableSources[0]
	);

	// Progress state
	let progress = $state(0);
	let framesProcessed = $state(0);
	let totalFrames = $state(0);
	let elapsedMs = $state(0);
	let _progressStartTime: number | null = null;
	let _progressTimer: number | null = null;

	let res: ExtractResult | undefined = $state(undefined);
	let resFilePath = $state('');
	let resError: unknown = $state(undefined);
	let savedPath = $state('');
	/** Whether the finished run used auto-save (captured at run start) */
	let autoSaveUsed = $state(false);
	/** Output-policy outcome from the app-shell finalize_output command */
	let outcome: FinalizeOutputResult | null = $state(null);
	/** Temp path of the last run — the JS-readable source for "Save as…" */
	let lastTempPath = $state('');
	/** Mutex against double-starting extraction (see runCmd) */
	let extractLock = false;

	// UI state is derived from existing state — no parallel state variable (§5.1).
	// ExtractResult.code is number | null; a null code maps to the error state.
	// $derived.by (not a plain $derived expression): res is assigned inside
	// callbacks, so the outer-flow narrowing would otherwise type it as never.
	const uiState = $derived.by((): 'empty' | 'loaded' | 'running' | 'done' | 'error' => {
		if (!filePath) return 'empty';
		if (inProgress) return 'running';
		if (resError != null || (res != null && res.code !== 0)) {
			return 'error';
		}
		if (res != null && res.code === 0) return 'done';
		return 'loaded';
	});

	// Svelte transitions are the fallback for webviews without View Transitions
	// (§7.3); when VT is supported they are disabled to avoid double animation.
	const slideDuration = $derived(
		viewTransitionsSupported || prefersReducedMotion.current ? 0 : 200
	);
	const fadeDuration = $derived(viewTransitionsSupported || prefersReducedMotion.current ? 0 : 150);

	// Fill percentage for the slider's accent track (the --fill custom property)
	const intervalFill = $derived(
		Math.min(
			100,
			Math.max(0, ((intervalMsStore.value - INTERVAL_MIN) / (INTERVAL_MAX - INTERVAL_MIN)) * 100)
		)
	);

	function resetRunState() {
		res = undefined;
		resError = undefined;
		resFilePath = '';
		savedPath = '';
		outcome = null;
		lastTempPath = '';
	}

	async function updateFileSize(path: string) {
		try {
			const info = await stat(path);
			// Guard against a slow stat resolving after a different file was acquired
			if (filePath === path) fileSize = info.size;
		} catch {
			// Not scoped or unreadable — the chip just omits the size
			if (filePath === path) fileSize = null;
		}
	}

	async function setupDragDrop() {
		const webview = getCurrentWebview();
		await webview.onDragDropEvent((event) => {
			if (event.payload.type === 'over' || event.payload.type === 'enter') {
				isDragging = true;
			} else if (event.payload.type === 'drop') {
				isDragging = false;
				if (event.payload.paths && event.payload.paths.length > 0) {
					// Switch to local source when a file is dropped
					activeSourceId = 'local';
					const droppedPath = event.payload.paths[0];
					const parts = droppedPath.split('/');
					handleAcquired({ filePath: droppedPath, fileName: parts[parts.length - 1] });
				}
			} else if (event.payload.type === 'leave') {
				isDragging = false;
			}
		});
	}

	function handleAcquired(file: VideoFile) {
		void withViewTransition(() => {
			resetRunState();
			filePath = file.filePath;
			fileName = file.fileName;
			fileSize = null;
			videoDuration = 0;
		});
		void updateFileSize(file.filePath);
	}

	function changeFile() {
		void withViewTransition(() => {
			resetRunState();
			filePath = '';
			fileName = '';
			fileSize = null;
			videoDuration = 0;
		});
	}

	function backToLoaded() {
		void withViewTransition(() => {
			resetRunState();
		});
	}

	$effect(() => {
		setupDragDrop().catch(console.error);
		getAvailableSources().then((sources) => {
			availableSources = sources;
		});
		if (hasCapability(backend, Capability.LANGUAGE_SELECTION) && backend.getSupportedLanguages) {
			loadSupportedLanguages();
		}
	});

	// Legacy profiles may store times as strings (an artifact of the old
	// string-loading store bug) — coerce to numbers for comparison and use.
	function asNumberOrUndefined(v: number | string | undefined): number | undefined {
		if (v === undefined || v === null) return undefined;
		const n = Number(v);
		return Number.isFinite(n) ? n : undefined;
	}

	// Vision returns minimal language identifiers ("ko"); older sessions and
	// profiles may hold full ones ("ko-KR"). Resolve a code against the current
	// list: exact match, then a prefix match in either direction, else unchanged.
	function resolveLanguageCode(code: string | undefined): string | undefined {
		if (!code) return code;
		if (supportedLanguages.some((l) => l.code === code)) return code;
		const match = supportedLanguages.find(
			(l) => code.startsWith(l.code + '-') || l.code.startsWith(code + '-')
		);
		return match ? match.code : code;
	}

	async function loadSupportedLanguages() {
		try {
			// If backend supports per-level language lists, fetch both
			if (
				hasCapability(backend, Capability.RECOGNITION_LEVEL_PER_LANGUAGE) &&
				backend.getSupportedLanguagesForLevel
			) {
				accurateLanguages = await backend.getSupportedLanguagesForLevel('accurate');
				fastLanguages = await backend.getSupportedLanguagesForLevel('fast');
				console.log('Loaded accurate languages:', accurateLanguages);
				console.log('Loaded fast languages:', fastLanguages);
				// Use accurate languages as the main list
				supportedLanguages = accurateLanguages;
			} else if (backend.getSupportedLanguages) {
				// Fallback to old method
				supportedLanguages = await backend.getSupportedLanguages();
				console.log('Loaded supported languages:', supportedLanguages);
			}
			// Resolve the stored code against the list (legacy full identifiers
			// like "ko-KR" map to minimal ones like "ko"); only fall back to the
			// first language when nothing matches — a blind reset would silently
			// change the OCR language and mark the profile as modified.
			const resolved = resolveLanguageCode(selectedLanguageStore.value);
			if (!resolved || !supportedLanguages.some((l) => l.code === resolved)) {
				selectedLanguageStore.value = supportedLanguages[0]?.code;
			} else if (resolved !== selectedLanguageStore.value) {
				selectedLanguageStore.value = resolved;
			}
		} catch (error) {
			console.error('Failed to load supported languages:', error);
		}
	}

	// Check if selected language supports each recognition level
	const supportsAccurate = $derived(
		!hasCapability(backend, Capability.RECOGNITION_LEVEL_PER_LANGUAGE) ||
			accurateLanguages.some((l: SupportedLanguage) => l.code === selectedLanguageStore.value)
	);
	const supportsFast = $derived(
		!hasCapability(backend, Capability.RECOGNITION_LEVEL_PER_LANGUAGE) ||
			fastLanguages.some((l: SupportedLanguage) => l.code === selectedLanguageStore.value)
	);

	// Auto-switch recognition level if current selection is not supported
	$effect(() => {
		if (hasCapability(backend, Capability.RECOGNITION_LEVEL_PER_LANGUAGE)) {
			if (recognitionLevelStore.value === 'fast' && !supportsFast && supportsAccurate) {
				recognitionLevelStore.value = 'accurate';
			} else if (recognitionLevelStore.value === 'accurate' && !supportsAccurate && supportsFast) {
				recognitionLevelStore.value = 'fast';
			}
		}
	});

	// "Skip duplicates" switch semantics: off = forwardFactor 1; toggling on
	// restores the last non-1 value (default 3) — mac-cli only passes
	// forwardFactor > 1, so without this the switch would appear dead.
	const skipDuplicates = $derived(forwardFactorStore.value > 1);

	$effect(() => {
		if (forwardFactorStore.value > 1) lastForwardFactorStore.value = forwardFactorStore.value;
	});

	function toggleSkipDuplicates(on: boolean) {
		if (on) {
			forwardFactorStore.value =
				lastForwardFactorStore.value > 1 ? lastForwardFactorStore.value : 3;
		} else {
			forwardFactorStore.value = 1;
		}
	}

	// Profiles: capture/apply the full settings bundle
	function captureSettings(): ProfileSettings {
		return {
			intervalMs: intervalMsStore.value,
			roi: roiStore.value,
			selectedLanguage: resolveLanguageCode(selectedLanguageStore.value),
			recognitionLevel: recognitionLevelStore.value,
			substitutions: substitutionsStore.value,
			forwardFactor: forwardFactorStore.value,
			startTimeMs: asNumberOrUndefined(startTimeMsStore.value),
			endTimeMs: asNumberOrUndefined(endTimeMsStore.value)
		};
	}

	function applySettings(s: ProfileSettings) {
		intervalMsStore.value = s.intervalMs;
		roiStore.value = s.roi ? JSON.parse(JSON.stringify(s.roi)) : s.roi;
		selectedLanguageStore.value = resolveLanguageCode(s.selectedLanguage);
		recognitionLevelStore.value = s.recognitionLevel;
		// Deep copy: substitutions are edited in place by the Substitutions component
		substitutionsStore.value = JSON.parse(JSON.stringify(s.substitutions));
		forwardFactorStore.value = s.forwardFactor;
		startTimeMsStore.value = asNumberOrUndefined(s.startTimeMs);
		endTimeMsStore.value = asNumberOrUndefined(s.endTimeMs);
	}

	// Deep copy so later in-place edits to current settings never mutate a saved profile
	function snapshotSettings(): ProfileSettings {
		return JSON.parse(JSON.stringify(captureSettings())) as ProfileSettings;
	}

	const profileNames = $derived(profilesStore.value.map((p) => p.name));
	const activeProfileDef = $derived(
		profilesStore.value.find((p) => p.name === activeProfileStore.value)
	);
	const isModified = $derived.by(() => {
		if (!activeProfileDef) return false;
		// Resolve the profile's language too, so legacy profiles saved with full
		// identifiers ("ko-KR") don't show a spurious '*' against the minimal
		// codes the current list uses ("ko").
		const profileSettings = {
			...activeProfileDef.settings,
			selectedLanguage: resolveLanguageCode(activeProfileDef.settings.selectedLanguage),
			startTimeMs: asNumberOrUndefined(activeProfileDef.settings.startTimeMs),
			endTimeMs: asNumberOrUndefined(activeProfileDef.settings.endTimeMs)
		};
		return !settingsEqual(captureSettings(), profileSettings);
	});

	function loadProfile(name: string) {
		const profile = profilesStore.value.find((p) => p.name === name);
		if (!profile) return;
		applySettings(profile.settings);
		activeProfileStore.value = name;
	}

	function saveAsProfile(name: string) {
		const trimmed = name.trim();
		if (!trimmed) return;
		const profile: Profile = {
			name: trimmed,
			settings: snapshotSettings(),
			updatedAt: Date.now()
		};
		const existingIndex = profilesStore.value.findIndex((p) => p.name === trimmed);
		if (existingIndex >= 0) {
			const updated = [...profilesStore.value];
			updated[existingIndex] = profile;
			profilesStore.value = updated;
		} else {
			profilesStore.value = [...profilesStore.value, profile];
		}
		activeProfileStore.value = trimmed;
	}

	function updateActiveProfile() {
		if (!activeProfileDef) return;
		profilesStore.value = profilesStore.value.map((p) =>
			p.name === activeProfileDef.name
				? { ...p, settings: snapshotSettings(), updatedAt: Date.now() }
				: p
		);
	}

	function deleteProfile(name: string) {
		profilesStore.value = profilesStore.value.filter((p) => p.name !== name);
		if (activeProfileStore.value === name) {
			activeProfileStore.value = undefined;
		}
	}

	function resetAllDefaults() {
		intervalMsStore.reset();
		roiStore.reset();
		selectedLanguageStore.value = supportedLanguages[0]?.code;
		recognitionLevelStore.reset();
		substitutionsStore.reset();
		forwardFactorStore.reset();
		startTimeMsStore.reset();
		endTimeMsStore.reset();
	}

	async function runCmd() {
		// Plain (non-reactive) mutex: inProgress is set inside the view-transition
		// callback, which can land a frame later on VT-capable webviews.
		if (!filePath || inProgress || extractLock) return;
		extractLock = true;

		autoSaveUsed = autoSaveStore.value;
		const runFilePath = filePath;
		const tempDirPath = await tempDir();
		// The backend only ever writes to a temp path. Output policy (unique
		// name, copy next to the video, fallback) lives in the app shell's
		// finalize_output command so alternative backends stay thin.
		const tempPath = `${tempDirPath}output-${crypto.randomUUID()}.srt`;
		const desiredPath = autoSaveUsed ? runFilePath.replace(/\.[^/.]+$/, '') + '.srt' : tempPath;

		// Reset previous run state and enter running in one transition (§5.1, §7.1).
		// Not awaited: the mutation runs in the transition callback, in order.
		void withViewTransition(() => {
			resetRunState();
			inProgress = true;
			progress = 0;
			framesProcessed = 0;
			totalFrames = 0;
			elapsedMs = 0;
		});

		_progressStartTime = Date.now();
		if (_progressTimer) {
			clearInterval(_progressTimer);
		}
		_progressTimer = setInterval(() => {
			if (_progressStartTime) {
				elapsedMs = Date.now() - _progressStartTime;
			}
		}, 1000);

		try {
			const output = await backend.extract({
				filePath: runFilePath,
				outputPath: tempPath,
				intervalMs: hasCapability(backend, Capability.OPTION_INTERVAL)
					? intervalMsStore.value
					: undefined,
				roi:
					hasCapability(backend, Capability.REGION_OF_INTEREST) && roiStore.value
						? roiStore.value.formatted
						: undefined,
				language: hasCapability(backend, Capability.LANGUAGE_SELECTION)
					? selectedLanguageStore.value
					: undefined,
				recognitionLevel: hasCapability(backend, Capability.RECOGNITION_LEVEL)
					? recognitionLevelStore.value
					: undefined,
				substitutions: substitutionsStore.value.filter((s) => s.regex.length > 0),
				forwardFactor: hasCapability(backend, Capability.FORWARD_FACTOR)
					? forwardFactorStore.value
					: undefined,
				startTimeMs: hasCapability(backend, Capability.START_END_TIME)
					? startTimeMsStore.value
					: undefined,
				endTimeMs: hasCapability(backend, Capability.START_END_TIME)
					? endTimeMsStore.value
					: undefined,
				onProgress: (progressObj) => {
					if (typeof progressObj.progressFraction === 'number')
						progress = progressObj.progressFraction;
					if (typeof progressObj.framesProcessed === 'number')
						framesProcessed = progressObj.framesProcessed;
					if (typeof progressObj.totalFrames === 'number') totalFrames = progressObj.totalFrames;
				}
			});

			if (output.code === 0) {
				// Finalize through the app shell: unique name, copy next to the
				// video, fallback. Kept inside "running" so the done state never
				// flashes half-initialized.
				const fin = await finalizeOutput(tempPath, desiredPath, runFilePath);
				void withViewTransition(() => {
					inProgress = false;
					// Discard the result if a different file was acquired mid-run (§5.1
					// reset path must not be undone by a stale completion)
					if (filePath !== runFilePath) return;
					res = output;
					outcome = fin;
					lastTempPath = tempPath;
					resFilePath = fin.outputPath ?? tempPath;
					resError = undefined;
				});
			} else {
				// Non-zero exit: extraction failed (backend contract).
				void withViewTransition(() => {
					inProgress = false;
					if (filePath !== runFilePath) return;
					res = output;
					outcome = null;
					resError = undefined;
				});
			}
		} catch (e) {
			console.error('error', e);
			void withViewTransition(() => {
				inProgress = false;
				if (filePath !== runFilePath) return;
				res = undefined;
				outcome = null;
				resError = e;
			});
		} finally {
			extractLock = false;
			if (_progressTimer) {
				clearInterval(_progressTimer);
				_progressTimer = null;
			}
			_progressStartTime = null;
		}
	}

	async function saveSrt() {
		// The temp copy of the last run is always JS-readable (temp fs scope).
		const source = lastTempPath || resFilePath;
		if (!source) return;

		const destPath = await save({
			title: 'Select file to save SRT',
			defaultPath: filePath ? filePath.replace(/\.[^/.]+$/, '') + '.srt' : 'output.srt'
		});

		if (destPath) {
			await copyFile(source, destPath);
			savedPath = destPath;
		}
	}

	async function revealInFinder() {
		// savedPath first: with auto-save off, resFilePath is the temp path and
		// savedPath is the user's real destination (§6 step 8).
		const target = savedPath || resFilePath;
		if (!target) return;
		await revealItemInDir(target);
	}

	// One-line settings summary for the run bar (decision 4)
	const summaryLine = $derived.by(() => {
		const parts: string[] = [];
		const lang = supportedLanguages.find((l) => l.code === selectedLanguageStore.value);
		parts.push(lang?.name || lang?.code || selectedLanguageStore.value || 'Auto language');
		if (hasCapability(backend, Capability.RECOGNITION_LEVEL)) {
			parts.push(recognitionLevelStore.value === 'fast' ? 'Fast' : 'Accurate');
		}
		if (hasCapability(backend, Capability.OPTION_INTERVAL)) {
			parts.push(`every ${intervalMsStore.value} ms`);
		}
		if (startTimeMsStore.value !== undefined || endTimeMsStore.value !== undefined) {
			const start =
				startTimeMsStore.value !== undefined
					? formatDuration(startTimeMsStore.value / 1000)
					: '0:00';
			const end =
				endTimeMsStore.value !== undefined ? formatDuration(endTimeMsStore.value / 1000) : 'end';
			parts.push(`range ${start}–${end}`);
		}
		const rel = roiStore.value?.selectionData?.relative;
		if (rel) {
			parts.push(`region: ${describeRoi(rel).toLowerCase()}`);
		}
		if (hasCapability(backend, Capability.FORWARD_FACTOR) && forwardFactorStore.value > 1) {
			parts.push(`skip ×${forwardFactorStore.value}`);
		}
		return parts.join(' · ');
	});

	const chipMeta = $derived(
		[
			fileSize !== null ? formatBytes(fileSize) : '',
			videoDuration > 0 ? formatDuration(videoDuration) : ''
		]
			.filter(Boolean)
			.join(' · ')
	);

	const savedName = $derived((savedPath || resFilePath).split('/').pop() ?? '');
	const intendedName = $derived.by(
		() => (outcome?.intendedOutputPath ?? '').split('/').pop() ?? ''
	);

	const errorMessage = $derived.by(() => {
		// In --json mode the sidecar logs errors as JSON lines on stdout, so
		// scan both streams for recognizable failure patterns.
		const stderr = (res?.stderr ?? '').toLowerCase();
		const stdout = (res?.stdout ?? '').toLowerCase();
		const errText = (
			resError instanceof Error ? resError.message : String(resError ?? '')
		).toLowerCase();
		const haystack = `${stderr}\n${stdout}\n${errText}`;
		if (/asset reader|eligible video track|codec|avfoundation/.test(haystack)) {
			return 'The video codec isn’t supported by the frame reader.';
		}
		if (/permission|denied|read-only|sandbox/.test(haystack)) {
			return 'macOS denied access to the video file or the destination.';
		}
		if (/no such file|not found|does not exist/.test(haystack)) {
			return 'The video file could not be found.';
		}
		return 'See the technical details below.';
	});

	const errorDetails = $derived(
		JSON.stringify(
			{
				error:
					resError != null
						? String(resError instanceof Error ? resError.message : resError)
						: undefined,
				result: res ?? undefined
			},
			null,
			2
		)
	);
</script>

{#if isDragging}
	<div class="drop-overlay" transition:fade={{ duration: fadeDuration }} aria-hidden="true">
		<div class="drop-overlay-label">Drop to {filePath ? 'replace video' : 'load video'}</div>
	</div>
{/if}

<div class="app-shell">
	<main class="page">
		<section class="card card-source">
			<h2>Source</h2>
			{#if !filePath}
				<div class="source-state" transition:slide={{ duration: slideDuration }}>
					{#if availableSources.length > 1}
						<!-- Slides in when the async source list loads instead of popping -->
						<div
							class="segmented"
							role="group"
							aria-label="Video source"
							transition:slide={{ duration: prefersReducedMotion.current ? 0 : 200 }}
						>
							{#each availableSources as source (source.id)}
								<button
									type="button"
									class={{ active: activeSourceId === source.id }}
									onclick={() => (activeSourceId = source.id)}
								>
									{source.label}
								</button>
							{/each}
						</div>
					{/if}
					{#if activeSource}
						{#key activeSourceId}
							{@const SourceComp = activeSource.component}
							<!-- Slides on source switches (dropzone and YouTube row have very
							     different heights). Not gated on viewTransitionsSupported: no VT
							     wraps this swap, and VT would crossfade instead of sliding. -->
							<div
								class="source-component"
								transition:slide={{ duration: prefersReducedMotion.current ? 0 : 200 }}
							>
								<SourceComp onAcquired={handleAcquired} {isDragging} />
							</div>
						{/key}
					{/if}
				</div>
			{:else}
				<div class="source-state" transition:slide={{ duration: slideDuration }}>
					<div class="file-chip">
						<svg
							width="20"
							height="20"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="1.5"
							aria-hidden="true"
						>
							<rect x="3" y="5" width="18" height="14" rx="2" />
							<path d="M10 9l5 3-5 3z" fill="currentColor" stroke="none" />
						</svg>
						<span class="name">{fileName}</span>
						{#if chipMeta}<span class="meta">{chipMeta}</span>{/if}
						<button type="button" class="btn ghost" onclick={changeFile}>Change</button>
					</div>
					<p class="field-hint chip-hint">
						Drop a different file anywhere in the window to replace it, or click Change to pick a
						new source.
					</p>
				</div>
			{/if}
		</section>

		{#if filePath}
			<section class="card" transition:slide={{ duration: slideDuration }}>
				<h2>Video — region &amp; range</h2>
				<VideoAreaSelector
					video={convertFileSrc(filePath)}
					template={backend.roiFormat ? backend.roiFormat() : undefined}
					initialSelection={roiStore.value}
					canRoi={Boolean(
						hasCapability(backend, Capability.REGION_OF_INTEREST) && backend.roiFormat
					)}
					startTimeMs={startTimeMsStore.value}
					endTimeMs={endTimeMsStore.value}
					onStartTimeChange={(v) => (startTimeMsStore.value = v)}
					onEndTimeChange={(v) => (endTimeMsStore.value = v)}
					onDurationChange={(d) => (videoDuration = d)}
					onChange={(e) => {
						roiStore.value = e;
					}}
				/>
			</section>
		{/if}

		<section class="card">
			<h2>Recognition</h2>

			{#if hasCapability(backend, Capability.LANGUAGE_SELECTION) && supportedLanguages.length > 0}
				<div class="field-row">
					<label for="language-select">Language</label>
					<select id="language-select" bind:value={selectedLanguageStore.value}>
						{#each supportedLanguages as language (language.code)}
							<option value={language.code}>
								{language.name || language.code}
							</option>
						{/each}
					</select>
				</div>
			{/if}

			{#if hasCapability(backend, Capability.RECOGNITION_LEVEL) && supportsAccurate && supportsFast}
				<!-- Slides open/closed when the selected language gains or loses level
				     support. Deliberately NOT gated on viewTransitionsSupported: no view
				     transition wraps this swap, and VT crossfades snapshots rather than
				     sliding siblings — slide gives the up/down motion. Reduced-motion only. -->
				<div
					class="field-row"
					transition:slide={{ duration: prefersReducedMotion.current ? 0 : 200 }}
				>
					<span class="field-label" id="level-label">Level</span>
					<div class="segmented" role="group" aria-labelledby="level-label">
						<button
							type="button"
							class={{ active: recognitionLevelStore.value === 'accurate' }}
							onclick={() => (recognitionLevelStore.value = 'accurate')}
						>
							Accurate
						</button>
						<button
							type="button"
							class={{ active: recognitionLevelStore.value === 'fast' }}
							onclick={() => (recognitionLevelStore.value = 'fast')}
						>
							Fast
						</button>
					</div>
					<span class="field-hint">Fast is ~2× quicker, slightly less precise</span>
				</div>
			{/if}

			{#if hasCapability(backend, Capability.OPTION_INTERVAL)}
				<div class="field-row">
					<label for="interval-range">Sample interval</label>
					<input
						type="range"
						id="interval-range"
						min={INTERVAL_MIN}
						max={INTERVAL_MAX}
						step="50"
						bind:value={intervalMsStore.value}
						style="--fill: {intervalFill}%"
					/>
					<input
						type="number"
						id="interval-number"
						min="100"
						step="50"
						style="width: 76px"
						aria-label="Sample interval in milliseconds"
						value={intervalMsStore.value}
						oninput={(e) => {
							const v = e.currentTarget.valueAsNumber;
							if (!isNaN(v)) intervalMsStore.value = v;
						}}
					/>
					<span class="field-hint">ms</span>
				</div>
			{/if}

			{#if hasCapability(backend, Capability.FORWARD_FACTOR)}
				<div class="field-row">
					<span class="field-label" id="skip-label">Skip duplicates</span>
					<span class="switch">
						<input
							type="checkbox"
							checked={skipDuplicates}
							onchange={(e) => toggleSkipDuplicates(e.currentTarget.checked)}
							aria-labelledby="skip-label"
						/>
						<span class="track"></span>
					</span>
					{#if skipDuplicates}
						<span class="field-hint">
							Look ahead
							<input
								type="number"
								min="1"
								max="10"
								style="width: 52px; padding: 3px 6px"
								aria-label="Frames to look ahead"
								value={forwardFactorStore.value}
								oninput={(e) => {
									const v = e.currentTarget.valueAsNumber;
									if (!isNaN(v)) forwardFactorStore.value = Math.max(1, Math.round(v));
								}}
							/>
							frames and skip repeats
						</span>
					{/if}
				</div>
			{/if}

			<Substitutions bind:substitutions={substitutionsStore.value} />

			<div class="reset-row">
				<button type="button" class="btn ghost" onclick={resetAllDefaults}>
					Reset all to defaults
				</button>
			</div>
		</section>
	</main>

	<div class="runbar">
		<div class="runbar-inner">
			<Profiles
				{profileNames}
				bind:activeProfile={activeProfileStore.value}
				{isModified}
				onLoad={loadProfile}
				onSaveAs={saveAsProfile}
				onUpdate={updateActiveProfile}
				onDelete={deleteProfile}
			/>

			{#if uiState === 'empty' || uiState === 'loaded'}
				<div class="runbar-state" transition:fade={{ duration: fadeDuration }}>
					<div class="summary-line">{summaryLine}</div>
					<label
						class="autosave-toggle"
						title="Save the .srt next to the video automatically. Off: you choose the location after extraction."
					>
						<span class="switch">
							<input type="checkbox" bind:checked={autoSaveStore.value} />
							<span class="track"></span>
						</span>
						Auto-save .srt
					</label>
					<button type="button" class="btn primary" disabled={!filePath} onclick={runCmd}>
						Extract subtitles
					</button>
				</div>
			{:else if uiState === 'running'}
				<div class="runbar-state" transition:fade={{ duration: fadeDuration }}>
					<Progress {progress} {framesProcessed} {totalFrames} {elapsedMs} />
				</div>
			{:else if uiState === 'done'}
				<div class="runbar-state" transition:fade={{ duration: fadeDuration }}>
					<span class="result-icon ok" aria-hidden="true">✓</span>
					{#if outcome?.wroteFile === false}
						<div class="summary-line">
							<b>Done.</b> No subtitles were detected in this video.
						</div>
						<button type="button" class="btn" onclick={backToLoaded}>Back</button>
					{:else if outcome?.usedFallback}
						<div class="summary-line">
							<b>Saved to a temporary location.</b> Couldn’t save next to the video{#if intendedName}
								({intendedName}){/if} — use Save as… to choose a destination.
						</div>
						<button type="button" class="btn primary" onclick={saveSrt}>Save as…</button>
					{:else if autoSaveUsed || savedPath}
						<div class="summary-line">
							<b>Saved</b> as {savedName}{#if autoSaveUsed && !savedPath}
								· next to the video{/if}
						</div>
						<button type="button" class="btn" onclick={revealInFinder}>Reveal in Finder</button>
						<button type="button" class="btn" onclick={saveSrt}>Save as…</button>
					{:else}
						<div class="summary-line">
							<b>Done.</b> Auto-save is off — choose where to save.
						</div>
						<button type="button" class="btn primary" onclick={saveSrt}>Save as…</button>
					{/if}
				</div>
			{:else}
				<div class="runbar-state" transition:fade={{ duration: fadeDuration }}>
					<span class="result-icon err" aria-hidden="true">✕</span>
					<div class="summary-line">
						<b>Extraction failed.</b>
						{errorMessage}
						<details class="error-details">
							<summary>Technical details</summary>
							<pre>{errorDetails}</pre>
						</details>
					</div>
					<button type="button" class="btn" onclick={backToLoaded}>Back</button>
				</div>
			{/if}
		</div>
	</div>
</div>

<style>
	.app-shell {
		min-height: 100vh;
		display: flex;
		flex-direction: column;
	}

	.page {
		flex: 1;
		width: 100%;
		max-width: 680px;
		margin: 0 auto;
		/* Small bottom gap only: the run bar is sticky and in flow, so at max
		   scroll the last card rests directly above it — a large bottom padding
		   (the prototype's 120px) just adds dead scrollable space. */
		padding: 20px 20px 24px;
		display: flex;
		flex-direction: column;
		gap: 16px;
	}

	.card {
		background: var(--card);
		border: 1px solid var(--border);
		border-radius: var(--radius);
		box-shadow: var(--shadow);
		padding: 16px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.card h2 {
		margin: 0;
		font-size: 12px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--text-3);
	}

	.source-state {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.file-chip {
		display: flex;
		align-items: center;
		gap: 10px;
		background: var(--field);
		border: 1px solid var(--border);
		border-radius: 10px;
		padding: 10px 12px;
	}

	.file-chip .name {
		font-weight: 500;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		flex: 1;
	}

	.file-chip .meta {
		color: var(--text-3);
		font-size: 12px;
		flex-shrink: 0;
		font-variant-numeric: tabular-nums;
	}

	.chip-hint {
		margin: 0;
	}

	.reset-row {
		display: flex;
		justify-content: flex-end;
	}

	.runbar {
		position: sticky;
		bottom: 0;
		z-index: 40;
		backdrop-filter: blur(12px);
		background: color-mix(in srgb, var(--card) 88%, transparent);
		border-top: 1px solid var(--border);
		padding: 14px 20px;
	}

	.runbar-inner {
		max-width: 680px;
		margin: 0 auto;
		display: flex;
		align-items: center;
		gap: 16px;
	}

	.runbar-state {
		display: flex;
		align-items: center;
		gap: 16px;
		flex: 1;
		min-width: 0;
	}

	.summary-line {
		flex: 1;
		min-width: 0;
		color: var(--text-2);
		font-size: 12.5px;
		line-height: 1.5;
	}

	.summary-line b {
		color: var(--text);
		font-weight: 600;
	}

	.autosave-toggle {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		font-size: 12.5px;
		color: var(--text-2);
		cursor: pointer;
		white-space: nowrap;
		flex-shrink: 0;
	}

	.result-icon {
		width: 34px;
		height: 34px;
		border-radius: 50%;
		display: flex;
		align-items: center;
		justify-content: center;
		font-size: 17px;
		flex-shrink: 0;
	}

	.result-icon.ok {
		background: color-mix(in srgb, var(--green) 18%, transparent);
		color: var(--green);
	}

	.result-icon.err {
		background: color-mix(in srgb, var(--red) 18%, transparent);
		color: var(--red);
	}

	.error-details {
		margin-top: 8px;
	}

	.error-details pre {
		margin: 6px 0 0;
		padding: 10px;
		border-radius: 8px;
		font-size: 11px;
		background: var(--field);
		border: 1px solid var(--border);
		max-height: 140px;
		overflow: auto;
		color: var(--text-2);
		white-space: pre-wrap;
	}

	.drop-overlay {
		position: fixed;
		inset: 0;
		z-index: 200;
		pointer-events: none;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.drop-overlay::before {
		content: '';
		position: absolute;
		inset: 10px;
		border: 2px dashed var(--accent);
		border-radius: var(--radius);
		background: color-mix(in srgb, var(--accent) 6%, transparent);
	}

	.drop-overlay-label {
		position: relative;
		background: var(--card);
		border: 1px solid var(--border);
		padding: 8px 16px;
		border-radius: 999px;
		font-weight: 600;
		box-shadow: var(--shadow);
	}
</style>
