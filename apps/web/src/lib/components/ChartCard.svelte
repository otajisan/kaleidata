<!--
  One chart in the gallery. The chart is drawn only while the card is on
  screen, and disposed when it leaves, so a long gallery stays light.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { describe, KIND_LABELS, toOption, type ChartOption } from '../charts/adapter';
	import { dataUrlToBlob, downloadBlob, imageFileName } from '../export';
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
	/** Makes a PNG of the drawn chart; set only while a chart is drawn. */
	let renderPng: (() => string) | null = $state(null);
	let saveFailed = $state(false);

	// The spec passed isValidSpec, so these should not throw; if they do, only
	// this card shows a failure. The title is cheap and needed at once; the
	// option walks the chart's data, so it is built only when the card is
	// first drawn (a wide file gives hundreds of cards, #55).
	const titled = $derived.by((): { title: string; ok: boolean } => {
		try {
			return { title: describe(spec), ok: true };
		} catch {
			return { title: KIND_LABELS[spec.kind], ok: false };
		}
	});
	const title = $derived(titled.title);
	let cached: { spec: ChartSpec; option: ChartOption | null } | null = null;

	/** The ECharts option of the spec, built once per spec; `null` for a table. */
	function optionOf(spec: ChartSpec): ChartOption | null {
		if (cached?.spec !== spec) cached = { spec, option: toOption(spec) };
		return cached.option;
	}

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
		failed = !titled.ok;
		if (!visible || !host || failed) return;
		let option: ChartOption | null;
		try {
			option = optionOf(spec);
		} catch {
			failed = true;
			return;
		}
		if (!option) return;
		let disposed = false;
		let dispose = () => {};
		import('../charts/echarts')
			.then(({ init }) => {
				if (disposed) return;
				const chart = init(host, undefined, { renderer: 'canvas' });
				try {
					chart.setOption(option);
				} catch {
					chart.dispose();
					failed = true;
					return;
				}
				const resize = new ResizeObserver(() => chart.resize());
				resize.observe(host);
				renderPng = () => chart.getDataURL({ type: 'png', pixelRatio: 2, backgroundColor: '#fff' });
				dispose = () => {
					renderPng = null;
					saveFailed = false;
					resize.disconnect();
					chart.dispose();
				};
			})
			.catch(() => {
				if (!disposed) failed = true;
			});
		return () => {
			disposed = true;
			dispose();
		};
	});

	function savePng() {
		if (!renderPng) return;
		try {
			downloadBlob(dataUrlToBlob(renderPng()), imageFileName(spec));
			saveFailed = false;
		} catch {
			saveFailed = true;
		}
	}
</script>

<article class="card" bind:this={card} data-testid="chart-card" data-kind={spec.kind}>
	<header>
		<h3>{title}</h3>
		{#if spec.kind !== 'table'}
			<button
				type="button"
				disabled={!renderPng}
				onclick={savePng}
				aria-label="{title} を PNG で保存"
			>
				PNG
			</button>
		{/if}
	</header>
	{#if saveFailed}
		<p class="note">PNG を作れませんでした。</p>
	{/if}
	<div class="body">
		{#if spec.kind === 'table'}
			{#if visible}
				<TableView {spec} />
			{/if}
		{:else}
			<!-- Kept mounted on failure, so that showing the message does not re-run the drawing. -->
			<div
				class="chart"
				class:hidden={failed}
				bind:this={canvasHost}
				role="img"
				aria-label={title}
			></div>
			{#if failed}
				<p>グラフを描画できませんでした。</p>
			{/if}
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

	header {
		display: flex;
		gap: 0.5rem;
		align-items: flex-start;
		justify-content: space-between;
		margin-bottom: 0.5rem;
	}

	.note {
		margin: 0 0 0.25rem;
		color: #b91c1c;
		font-size: 0.75rem;
	}

	h3 {
		margin: 0;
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

	.hidden {
		display: none;
	}
</style>
