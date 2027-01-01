<script lang="ts">
	import type { Substitution } from '$lib/backend-common';

	let { substitutions = $bindable() }: { substitutions: Substitution[] } = $props();
	let showSubstitutions = $state(false);
	let testInput = $state('');

	function addSubstitution() {
		substitutions = [...substitutions, { regex: '', replacement: '' }];
	}

	function removeSubstitution(index: number) {
		const newSubs = [...substitutions];
		newSubs.splice(index, 1);
		substitutions = newSubs;
	}

	function activeCount() {
		return substitutions.filter((s: { regex: string }) => s.regex.trim() !== '').length;
	}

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

<div class="substitutions-wrapper">
	<button
		type="button"
		class="toggle-subs-btn"
		onclick={() => (showSubstitutions = !showSubstitutions)}
	>
		{showSubstitutions ? 'Hide' : 'Configure'} Substitutions ({activeCount()})
	</button>

	{#if showSubstitutions}
		<div class="substitutions-container">
			{#each substitutions as sub, i (sub)}
				<div class="row substitution-row">
					<input
						class={['sub-input', { invalid: !!compiledSubstitutions[i]?.error }]}
						bind:value={sub.regex}
						placeholder="Regex Pattern"
					/>
					<span>→</span>
					<input class="sub-input" bind:value={sub.replacement} placeholder="Replacement" />
					<button type="button" onclick={() => removeSubstitution(i)}>X</button>
				</div>
			{/each}
			<button type="button" onclick={addSubstitution}> Add Substitution </button>

			<div class="tester">
				<span class="tester-label">Tester</span>
				<textarea
					bind:value={testInput}
					rows="3"
					placeholder="Paste example text here"
					aria-label="Test input"
				></textarea>
				{#if errorText}
					<span class="tester-error">{errorText}</span>
				{/if}
				<textarea value={testOutput} rows="3" readonly placeholder="Result" aria-label="Test output"
				></textarea>
			</div>
		</div>
	{/if}
</div>

<style>
	.substitutions-wrapper {
		width: 100%;
		max-width: 600px;
		display: flex;
		flex-direction: column;
		align-items: center;
		margin-bottom: 1rem;
	}

	.substitutions-container {
		display: flex;
		flex-direction: column;
		gap: 8px;
		align-items: center;
		width: 100%;
		padding: 1rem;
		border: 1px solid #ccc;
		border-radius: 8px;
		margin-top: 0.5rem;
	}

	.substitution-row {
		display: flex;
		align-items: center;
		gap: 8px;
		width: 100%;
	}

	.sub-input {
		flex: 1;
		min-width: 0;
	}

	.toggle-subs-btn {
		background: none;
		border: none;
		color: #666;
		text-decoration: underline;
		cursor: pointer;
		font-size: 0.9rem;
		padding: 0.5rem;
	}

	.toggle-subs-btn:hover {
		color: #333;
	}

	.tester {
		display: flex;
		flex-direction: column;
		gap: 8px;
		width: 100%;
		margin-top: 4px;
		padding-top: 12px;
		border-top: 1px solid #e0e0e0;
	}

	.tester-label {
		align-self: flex-start;
		font-size: 0.85rem;
		color: #666;
	}

	.tester textarea {
		width: 100%;
		box-sizing: border-box;
		border: 1px solid #ccc;
		border-radius: 8px;
		padding: 8px;
		font-family: inherit;
		font-size: 0.9rem;
		resize: vertical;
		color: inherit;
		background-color: #ffffff;
	}

	.tester textarea[readonly] {
		background-color: #f0f0f0;
	}

	.tester-error {
		align-self: flex-start;
		color: #c0392b;
		font-size: 0.8rem;
		white-space: pre-line;
	}

	.sub-input.invalid {
		border-color: #c0392b;
	}

	@media (prefers-color-scheme: dark) {
		.toggle-subs-btn {
			color: #aaa;
		}
		.toggle-subs-btn:hover {
			color: #fff;
		}
		.tester {
			border-top-color: #444;
		}
		.tester-label {
			color: #aaa;
		}
		.tester textarea {
			background-color: #0f0f0f98;
			border-color: #555;
		}
		.tester textarea[readonly] {
			background-color: #1c1c1c;
		}
		.tester-error {
			color: #e74c3c;
		}
		.sub-input.invalid {
			border-color: #e74c3c;
		}
	}
</style>
