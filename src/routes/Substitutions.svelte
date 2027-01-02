<script lang="ts">
	import type { Substitution } from '$lib/backend-common';

	let { substitutions = $bindable() }: { substitutions: Substitution[] } = $props();
	let testInput = $state('');

	function addSubstitution() {
		substitutions = [...substitutions, { regex: '', replacement: '' }];
	}

	function removeSubstitution(index: number) {
		const newSubs = [...substitutions];
		newSubs.splice(index, 1);
		substitutions = newSubs;
	}

	const activeCount = $derived(
		substitutions.filter((s: { regex: string }) => s.regex.trim() !== '').length
	);

	interface CompiledSubstitution {
		regex: RegExp | null;
		error: string | null;
	}

	// The 'g' flag mirrors the backend's replacingOccurrences, which replaces all matches
	const compiledSubstitutions = $derived.by(() =>
		substitutions.map((s): CompiledSubstitution => {
			if (s.regex.length === 0) return { regex: null, error: null };
			try {
				return { regex: new RegExp(s.regex, 'g'), error: null };
			} catch (e) {
				return { regex: null, error: e instanceof Error ? e.message : String(e) };
			}
		})
	);

	const testOutput = $derived.by(() => {
		let text = testInput;
		compiledSubstitutions.forEach((compiled, i) => {
			if (compiled.regex) {
				text = text.replace(compiled.regex, substitutions[i].replacement);
			}
		});
		return text;
	});

	const errorText = $derived(
		compiledSubstitutions
			.flatMap((c, i) => (c.error ? [`Pattern ${i + 1}: ${c.error}`] : []))
			.join('\n')
	);
</script>

<details class="substitutions">
	<summary>Substitutions <span class="badge">{activeCount}</span></summary>
	<div class="subs-body">
		{#each substitutions as sub, i (sub)}
			<div class="sub-row">
				<input
					class={['sub-input', { invalid: !!compiledSubstitutions[i]?.error }]}
					bind:value={sub.regex}
					placeholder="Regex pattern"
					aria-label="Regex pattern {i + 1}"
				/>
				<span class="arrow" aria-hidden="true">→</span>
				<input
					class="sub-input"
					bind:value={sub.replacement}
					placeholder="Replacement"
					aria-label="Replacement {i + 1}"
				/>
				<button
					type="button"
					class="btn ghost danger sub-remove"
					onclick={() => removeSubstitution(i)}
					aria-label="Remove substitution {i + 1}"
				>
					✕
				</button>
			</div>
		{/each}
		<div>
			<button type="button" class="btn" onclick={addSubstitution}>+ Add substitution</button>
		</div>

		<div class="tester">
			<div>
				<label for="test-input">Test input</label>
				<textarea
					id="test-input"
					bind:value={testInput}
					rows="3"
					placeholder="Paste example text here"
				></textarea>
			</div>
			<div>
				<label for="test-output">Result</label>
				<textarea id="test-output" value={testOutput} rows="3" readonly placeholder="Result"
				></textarea>
			</div>
		</div>
		{#if errorText}
			<div class="regex-error">{errorText}</div>
		{/if}
	</div>
</details>

<style>
	.subs-body {
		display: flex;
		flex-direction: column;
		gap: 10px;
		margin-top: 12px;
	}

	.sub-row {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.sub-input {
		flex: 1;
		min-width: 0;
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 12px;
	}

	.sub-input.invalid {
		border-color: var(--red);
	}

	.arrow {
		color: var(--text-3);
	}

	.sub-remove {
		padding: 6px 10px;
		flex-shrink: 0;
	}

	.tester {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 8px;
	}

	.tester label {
		font-size: 11px;
		color: var(--text-3);
		display: block;
		margin-bottom: 3px;
	}

	.tester textarea {
		width: 100%;
		resize: vertical;
		min-height: 56px;
		font-size: 12px;
	}

	.tester textarea[readonly] {
		background: var(--card-2);
	}

	.regex-error {
		color: var(--red);
		font-size: 12px;
		white-space: pre-line;
	}
</style>
