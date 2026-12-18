<!-- Cards for every chart the data supports, in the order the core gives. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { breathe } from '../breathe';
	import { KIND_LABELS } from '../charts/adapter';
	import { ChartState, type Rebuild } from '../charts/chart-state.svelte';
	import type { ChartTheme } from '../charts/themes';
	import { KIND_TONES } from '../charts/tones';
	import type { Analysis, ChartKind } from '../spec';
	import BulkSave from './BulkSave.svelte';
	import ChartCard from './ChartCard.svelte';
	import RejectedList from './RejectedList.svelte';

	interface Props {
		analysis: Analysis;
		theme: ChartTheme;
		rebuild: Rebuild;
	}

	let { analysis, theme, rebuild }: Props = $props();

	const charts = $derived(
		analysis.specs.map((spec, i) => new ChartState(spec, analysis.bindings[i] ?? { channels: {} }))
	);

	/** Kinds in the order they first appear, with how many charts each has. */
	const kinds = $derived.by(() => {
		const counts: Partial<Record<ChartKind, number>> = {};
		for (const spec of analysis.specs) counts[spec.kind] = (counts[spec.kind] ?? 0) + 1;
		// Integer-like keys aside, objects keep the order keys were added in.
		return Object.entries(counts) as [ChartKind, number][];
	});

	/** The kind shown, or null for all. */
	let only = $state<ChartKind | null>(null);
	const filtered = $derived(only ? charts.filter((chart) => chart.spec.kind === only) : charts);

	/**
	 * Cards added in one task. A wide file gives hundreds of cards, and making
	 * them all at once would block the UI for a moment.
	 */
	const CARDS_PER_TASK = 60;
	let shown = $state(CARDS_PER_TASK);

	onMount(() => {
		let left = false;
		void (async () => {
			while (shown < charts.length) {
				await breathe();
				if (left) return;
				shown += CARDS_PER_TASK;
			}
		})();
		return () => {
			left = true;
		};
	});
</script>

{#if charts.length > 0}
	<div class="toolbar">
		<div class="kinds" role="group" aria-label="グラフの種類で絞り込む" data-testid="kind-filter">
			<button type="button" class="chip" aria-pressed={only === null} onclick={() => (only = null)}>
				すべて <span class="count">{charts.length}</span>
			</button>
			{#each kinds as [kind, count] (kind)}
				<button
					type="button"
					class="chip"
					aria-pressed={only === kind}
					data-kind={kind}
					onclick={() => (only = only === kind ? null : kind)}
				>
					<span class="dot tone-{KIND_TONES[kind]}"></span>
					{KIND_LABELS[kind]}
					<span class="count">{count}</span>
				</button>
			{/each}
		</div>
		<BulkSave charts={filtered} filtered={only !== null} {theme} />
	</div>
{/if}
<div class="gallery" data-testid="gallery" aria-busy={shown < charts.length}>
	{#each filtered.slice(0, shown) as chart (chart)}
		<ChartCard {chart} schema={analysis.schema} {theme} {rebuild} />
	{:else}
		<p class="empty" data-testid="gallery-empty">このデータで描けるグラフはありませんでした。</p>
	{/each}
</div>
<RejectedList rejected={analysis.rejected} omitted={analysis.omitted} schema={analysis.schema} />

<style>
	.toolbar {
		display: flex;
		flex-direction: column;
		gap: 0.75rem;
		margin-bottom: 1.25rem;
	}

	.kinds {
		display: flex;
		flex-wrap: wrap;
		gap: 0.375rem;
	}

	.chip {
		min-height: 2rem;
		padding: 0 0.75rem;
		border-radius: 999px;
		font-weight: 500;
	}

	.chip[aria-pressed='true'] {
		border-color: var(--text);
		background: var(--text);
		color: var(--page);
	}

	.chip[aria-pressed='true'] .count {
		color: inherit;
		opacity: 0.7;
	}

	.count {
		color: var(--muted);
		font-size: 0.75rem;
	}

	.dot {
		width: 0.5rem;
		height: 0.5rem;
		border-radius: 50%;
		background: var(--tone);
	}

	.gallery {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(100%, 380px), 1fr));
		gap: 1.25rem;
		/* An open editor must not stretch its neighbours. */
		align-items: start;
	}

	.empty {
		grid-column: 1 / -1;
		padding: 3rem 1rem;
		border: 1px dashed var(--border);
		border-radius: var(--radius-l);
		color: var(--muted);
		text-align: center;
	}
</style>
