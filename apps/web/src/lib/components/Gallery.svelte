<!-- Cards for every chart the data supports, in the order the core gives. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { breathe } from '../breathe';
	import { ChartState, type Rebuild } from '../charts/chart-state.svelte';
	import type { ChartTheme } from '../charts/themes';
	import type { Analysis } from '../spec';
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
	<BulkSave {charts} {theme} />
{/if}
<div class="gallery" data-testid="gallery" aria-busy={shown < charts.length}>
	{#each charts.slice(0, shown) as chart (chart)}
		<ChartCard {chart} schema={analysis.schema} {theme} {rebuild} />
	{:else}
		<p data-testid="gallery-empty">このデータで描けるグラフはありませんでした。</p>
	{/each}
</div>
<RejectedList rejected={analysis.rejected} omitted={analysis.omitted} schema={analysis.schema} />

<style>
	.gallery {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
		gap: 1rem;
		/* An open editor must not stretch its neighbours. */
		align-items: start;
	}
</style>
