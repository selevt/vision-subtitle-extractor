import { tick } from 'svelte';

type VTDocument = Document & {
	startViewTransition?: (cb: () => Promise<void>) => { finished: Promise<void> };
};

/** True when the webview supports same-document View Transitions (Safari/WKWebView 18+). */
export const viewTransitionsSupported: boolean =
	typeof document !== 'undefined' &&
	typeof (document as VTDocument).startViewTransition === 'function';

/**
 * Runs a state update inside a same-document View Transition when the
 * webview supports it (Safari/WKWebView 18+); otherwise just runs the update.
 * Wrap DISCRETE SYNCHRONOUS mutations only (empty<->loaded, run-bar state
 * swaps) — never continuous updates like progress ticks, and never a callback
 * that awaits backend.extract(): the callback's promise controls when the new
 * snapshot is captured, so an awaited extraction would swallow the running
 * state's transition entirely.
 */
export async function withViewTransition(update: () => void | Promise<void>): Promise<void> {
	const doc = document as VTDocument;
	const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
	if (reduceMotion || typeof doc.startViewTransition !== 'function') {
		await update();
		return;
	}
	const transition = doc.startViewTransition(async () => {
		await update();
		await tick(); // let Svelte flush the DOM before the new snapshot is captured
	});
	await transition.finished.catch(() => {});
}
