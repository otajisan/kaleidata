<!--
  One chart in the gallery. The chart is drawn only while the card is on
  screen, and disposed when it leaves, so a long gallery stays light.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { describe, KIND_LABELS, toOption, type ChartOption } from '../charts/adapter';
	import { echartsTheme, THEMES, type ChartTheme } from '../charts/themes';
	import type { ImageFormat } from '../charts/render';
	import { chartFileName, downloadBlob, specJson } from '../export';
	import type { ChartSpec } from '../spec';
	import TableView from './TableView.svelte';

	interface Props {
		spec: ChartSpec;
		theme?: ChartTheme;
	}

	let { spec, theme = THEMES.light }: Props = $props();

	let card: HTMLElement | undefined = $state();
	let canvasHost: HTMLDivElement | undefined = $state();
	let visible = $state(false);
	let failed = $state(false);
	/** True while the chart is drawn on the card. */
	let drawn = $state(false);
	let menu: HTMLDetailsElement | undefined = $state();
	let saving = $state(false);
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

	// Draw while visible; dispose on leaving or when the spec or theme changes. The
	// effect writes `failed` but never reads it, so a failure does not re-run it.
	$effect(() => {
		const host = canvasHost;
		failed = !titled.ok;
		if (!titled.ok || !visible || !host) return;
		const colors = theme;
		const built = optionOf(spec, colors);
		if (!built.ok) {
			failed = true;
			return;
		}
		const option = built.option;
		if (!option) return;
		let disposed = false;
		let dispose = () => {};
		import('../charts/echarts')
			.then(({ init }) => {
				if (disposed) return;
				const chart = init(host, echartsTheme(colors), { renderer: 'canvas' });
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

	type SaveFormat = ImageFormat | 'json';

	const formats = $derived<SaveFormat[]>(spec.kind === 'table' ? ['json'] : ['png', 'svg', 'json']);

	async function save(format: SaveFormat) {
		if (saving) return;
		saving = true;
		saveFailed = false;
		if (menu) menu.open = false;
		const target = spec;
		const colors = theme;
		try {
			let blob: Blob;
			if (format === 'json') {
				blob = new Blob([specJson(target)], { type: 'application/json' });
			} else {
				const { renderImage } = await import('../charts/render');
				blob = await renderImage(target, format, colors);
			}
			downloadBlob(blob, chartFileName(target, format));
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
