<!-- Saves the chosen charts of the gallery, or all of them, as one file (ADR-0023). -->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import type { BulkFormat } from '../bulk';
	import type { ChartState } from '../charts/chart-state.svelte';
	import type { ChartTheme } from '../charts/themes';
	import { downloadBlob } from '../export';

	interface Props {
		charts: ChartState[];
		theme: ChartTheme;
	}

	let { charts, theme }: Props = $props();

	const FORMATS: { value: BulkFormat; label: string }[] = [
		{ value: 'png', label: 'PNG（zip）' },
		{ value: 'svg', label: 'SVG（zip）' },
		{ value: 'json', label: 'JSON（zip）' },
		{ value: 'html', label: 'HTML（1 ファイル）' }
	];

	let format = $state<BulkFormat>('png');
	let running = $state.raw<{ stop: AbortController; total: number } | null>(null);
	let done = $state(0);
	let message = $state('');

	const selected = $derived(charts.filter((chart) => chart.selected));
	const targets = $derived(selected.length > 0 ? selected : charts);

	// Leaving the gallery (another file) stops the work.
	onDestroy(() => running?.stop.abort());

	function leftOut(tables: number, failed: number): string {
		const parts = [];
		if (tables > 0) parts.push(`テーブル ${tables} 件は画像にできないため、入れていません。`);
		if (failed > 0) parts.push(`${failed} 件は描けなかったため、入れていません。`);
		return parts.join('');
	}

	async function save() {
		if (running) return;
		// What is saved is fixed now, whatever is edited meanwhile.
		const saved = targets.map(({ spec, look }) => ({ spec, look }));
		const stop = new AbortController();
		running = { stop, total: saved.length };
		done = 0;
		message = '';
		try {
			const { saveCharts } = await import('../bulk');
			const result = await saveCharts(saved, {
				format,
				theme,
				signal: stop.signal,
				onProgress: (n) => (done = n)
			});
			if (!result) {
				message = '中止しました。';
			} else if (!result.blob) {
				message = `保存できるグラフがありませんでした。${leftOut(result.tables, result.failed)}`;
			} else {
				downloadBlob(result.blob, result.fileName);
				message = `${result.saved} 件を保存しました。${leftOut(result.tables, result.failed)}`;
			}
		} catch {
			// No details: they could hold user data (ADR-0001).
			message = 'ファイルを作れませんでした。';
		} finally {
			running = null;
		}
	}
</script>

<div class="bulk" role="group" aria-label="まとめて保存" data-testid="bulk-save">
	<span data-testid="bulk-count">
		{#if selected.length > 0}
			{selected.length} 件を選択中
		{:else}
			全 {charts.length} 件（カードの「選ぶ」で絞れます）
		{/if}
	</span>
	{#if selected.length > 0}
		<button
			type="button"
			onclick={() => {
				for (const chart of selected) chart.selected = false;
			}}
		>
			選択を解除
		</button>
	{/if}
	<label>
		形式
		<select bind:value={format} disabled={running !== null}>
			{#each FORMATS as { value, label } (value)}
				<option {value}>{label}</option>
			{/each}
		</select>
	</label>
	{#if running}
		<progress value={done} max={running.total} aria-label="保存の進み具合"></progress>
		<span>{done} / {running.total}</span>
		<button type="button" onclick={() => running?.stop.abort()}>中止</button>
	{:else}
		<button type="button" onclick={save}>まとめて保存</button>
	{/if}
	<span role="status" data-testid="bulk-message">{message}</span>
</div>

<style>
	.bulk {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
		margin-bottom: 1rem;
		font-size: 0.875rem;
	}
</style>
