<!--
  One chart in the gallery. The chart is drawn only while the card is on
  screen, and disposed when it leaves, so a long gallery stays light.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { toOption, type ChartOption } from '../charts/adapter';
	import type { ChartState, Rebuild } from '../charts/chart-state.svelte';
	import { applyLook, DEFAULT_LOOK, withFirstColor } from '../charts/edit';
	import { echartsTheme, THEMES, type ChartTheme } from '../charts/themes';
	import type { ImageFormat } from '../charts/render';
	import { chartFileName, downloadBlob, specJson } from '../export';
	import type { ChartSpec, Schema } from '../spec';
	import ChartEditor from './ChartEditor.svelte';
	import TableView from './TableView.svelte';

	interface Props {
		chart: ChartState;
		schema: Schema;
		rebuild: Rebuild;
		theme?: ChartTheme;
	}

	let { chart, schema, rebuild, theme = THEMES.light }: Props = $props();

	let card: HTMLElement | undefined = $state();
	let canvasHost: HTMLDivElement | undefined = $state();
	let visible = $state(false);
	let failed = $state(false);
	/** True while the chart is drawn on the card. */
	let drawn = $state(false);
	let menu: HTMLDetailsElement | undefined = $state();
	let saving = $state(false);
	let saveFailed = $state(false);
	let editing = $state(false);

	const spec = $derived(chart.spec);
	const title = $derived(chart.title);
	// Read one by one, so that typing a title, which is not drawn on the card,
	// does not redraw the chart.
	const xName = $derived(chart.look.xName);
	const yName = $derived(chart.look.yName);
	const legend = $derived(chart.look.legend);
	const color = $derived(chart.look.color);
	const colors = $derived(withFirstColor(theme, color));

	// The spec passed isValidSpec, so building the option should not throw; if
	// it does, only this card shows a failure. The option walks the chart's
	// data, so it is built only when the card is first drawn (a wide file gives
	// hundreds of cards, #55).
	let cached: {
		spec: ChartSpec;
		theme: ChartTheme;
		option: ChartOption | null;
		ok: boolean;
	} | null = null;

	/**
	 * The ECharts option of the spec (`null` for a table), built once per
	 * spec and theme.
	 * A failure is remembered too, so that it is not retried on every redraw.
	 */
	function optionOf(
		spec: ChartSpec,
		theme: ChartTheme
	): { option: ChartOption | null; ok: boolean } {
		if (cached?.spec !== spec || cached.theme !== theme) {
			try {
				cached = { spec, theme, option: toOption(spec, theme), ok: true };
			} catch {
				cached = { spec, theme, option: null, ok: false };
			}
		}
		return cached;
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

	// Draw while visible; dispose on leaving or when the spec, the theme or the look changes. The
	// effect writes `failed` but never reads it, so a failure does not re-run it.
	$effect(() => {
		const host = canvasHost;
		const chartTheme = echartsTheme(colors);
		const look = { ...DEFAULT_LOOK, xName, yName, legend };
		failed = false;
		if (!visible || !host) return;
		const built = optionOf(spec, colors);
		if (!built.ok) {
			failed = true;
			return;
		}
		if (!built.option) return;
		const option = applyLook(built.option, look);
		let disposed = false;
		let dispose = () => {};
		import('../charts/echarts')
			.then(({ init }) => {
				if (disposed) return;
				const chart = init(host, chartTheme, { renderer: 'canvas' });
				try {
					chart.setOption(option);
				} catch {
					chart.dispose();
					failed = true;
					return;
				}
				drawn = true;
				const resize = new ResizeObserver(() => chart.resize());
				resize.observe(host);
				dispose = () => {
					drawn = false;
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

	type SaveFormat = ImageFormat | 'html' | 'json';

	const formats = $derived<SaveFormat[]>(
		spec.kind === 'table' ? ['html', 'json'] : ['png', 'svg', 'html', 'json']
	);

	async function save(format: SaveFormat) {
		if (saving) return;
		saving = true;
		saveFailed = false;
		if (menu) menu.open = false;
		const target = spec;
		const { look } = chart;
		const savedTheme = theme;
		try {
			let blob: Blob;
			if (format === 'json') {
				blob = new Blob([specJson(target)], { type: 'application/json' });
			} else if (format === 'html') {
				const { chartsHtml } = await import('../html');
				const html = chartsHtml({ theme: savedTheme, charts: [{ spec: target, look }] }, title);
				blob = new Blob([html], { type: 'text/html' });
			} else {
				const { renderImage } = await import('../charts/render');
				blob = await renderImage(target, format, savedTheme, look);
			}
			downloadBlob(blob, chartFileName(target, format, look.title));
		} catch {
			// No details: they could hold user data (ADR-0001).
			saveFailed = true;
		} finally {
			saving = false;
		}
	}
</script>

<article
	class="card"
	bind:this={card}
	data-testid="chart-card"
	data-kind={spec.kind}
	data-drawn={drawn}
>
	<header>
		<h3>{title}</h3>
		<label class="select">
			<input type="checkbox" bind:checked={chart.selected} aria-label="{title} を選ぶ" />
			選ぶ
		</label>
		{#if spec.kind !== 'table'}
			<button
				type="button"
				class="edit"
				aria-expanded={editing}
				aria-label="{title} を編集"
				onclick={() => (editing = !editing)}
			>
				編集
			</button>
		{/if}
		<!-- The shared name lets only one menu in the gallery be open at a time. -->
		<details class="save" name="save" bind:this={menu}>
			<summary aria-label="{title} を保存">保存</summary>
			<div class="formats">
				{#each formats as format (format)}
					<button
						type="button"
						disabled={saving}
						onclick={() => save(format)}
						aria-label="{title} を {format.toUpperCase()} で保存"
					>
						{format.toUpperCase()}
					</button>
				{/each}
			</div>
		</details>
	</header>
	{#if saveFailed}
		<p class="note" role="alert">ファイルを作れませんでした。</p>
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
	{#if editing}
		<ChartEditor {chart} {schema} {theme} {rebuild} />
	{/if}
</article>

<style>
	.card {
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--surface);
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
		color: var(--danger);
		font-size: 0.75rem;
	}

	.select,
	.edit {
		flex: none;
		font-size: 0.8125rem;
	}

	.save {
		position: relative;
		flex: none;
		font-size: 0.8125rem;
	}

	summary {
		cursor: pointer;
	}

	.formats {
		position: absolute;
		right: 0;
		z-index: 1;
		display: flex;
		gap: 0.25rem;
		padding: 0.375rem;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: var(--surface);
	}

	h3 {
		margin: 0;
		font-size: 0.9375rem;
		flex: 1;
		min-width: 0;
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
