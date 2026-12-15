<!--
  One chart in the gallery. The chart is drawn only while the card is on
  screen, and disposed when it leaves, so a long gallery stays light.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { describe, toOption } from '../charts/adapter';
	import type { ChartSpec } from '../spec';
	import TableView from './TableView.svelte';

	interface Props {
		spec: ChartSpec;
	}

	let { spec }: Props = $props();

	let card: HTMLElement | undefined = $state();
	let canvasHost: HTMLDivElement | undefined = $state();
	let visible = $state(false);
	let failed = $state(false);

	const title = $derived(describe(spec));

	onMount(() => {
		if (!card) return;
		const observer = new IntersectionObserver(
			(entries) => {
				visible = entries.some((entry) => entry.isIntersecting);
			},
			{ rootMargin: '200px 0px' }
		);
		observer.observe(card);
		return () => observer.disconnect();
	});

	// Draw while visible; dispose on leaving or when the spec changes.
	$effect(() => {
		const host = canvasHost;
		const option = toOption(spec);
		if (!visible || !host || !option) return;
		let disposed = false;
		let dispose = () => {};
		import('../charts/echarts')
			.then(({ init }) => {
				if (disposed) return;
				const chart = init(host, undefined, { renderer: 'canvas' });
				chart.setOption(option);
				const resize = new ResizeObserver(() => chart.resize());
				resize.observe(host);
				dispose = () => {
					resize.disconnect();
					chart.dispose();
				};
			})
			.catch(() => (failed = true));
		return () => {
			disposed = true;
			dispose();
		};
	});
</script>

<article class="card" bind:this={card} data-testid="chart-card" data-kind={spec.kind}>
	<h3>{title}</h3>
	<div class="body">
		{#if spec.kind === 'table'}
			{#if visible}
				<TableView {spec} />
			{/if}
		{:else if failed}
			<p>グラフを描画できませんでした。</p>
		{:else}
			<div class="chart" bind:this={canvasHost} role="img" aria-label={title}></div>
		{/if}
	</div>
</article>

<style>
	.card {
		border: 1px solid #ddd;
		border-radius: 8px;
		padding: 0.75rem;
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	h3 {
		margin: 0 0 0.5rem;
		font-size: 0.9375rem;
		overflow-wrap: anywhere;
	}

	.body {
		height: 280px;
		min-height: 0;
	}

	.chart {
		width: 100%;
		height: 100%;
	}
</style>
