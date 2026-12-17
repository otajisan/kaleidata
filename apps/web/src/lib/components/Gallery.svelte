<!-- Cards for every chart the data supports, in the order the core gives. -->
<script lang="ts">
	import type { ChartTheme } from '../charts/themes';
	import type { Analysis } from '../spec';
	import ChartCard from './ChartCard.svelte';
	import RejectedList from './RejectedList.svelte';

	interface Props {
		analysis: Analysis;
		theme: ChartTheme;
	}

	let { analysis, theme }: Props = $props();
</script>

<div class="gallery" data-testid="gallery">
	{#each analysis.specs as spec, i (i)}
		<ChartCard {spec} {theme} />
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
	}
</style>
