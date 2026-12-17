<!-- Cards for every chart the data supports, in the order the core gives. -->
<script lang="ts">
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
</script>

{#if charts.length > 0}
	<BulkSave {charts} {theme} />
{/if}
<div class="gallery" data-testid="gallery">
	{#each charts as chart (chart)}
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
