<!-- Saves the chosen charts of the gallery, or all of them, as one file (ADR-0023). -->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import type { BulkFormat } from '../bulk';
	import type { ChartState } from '../charts/chart-state.svelte';
	import type { ChartTheme } from '../charts/themes';
	import { downloadBlob } from '../export';
	import Icon from './Icon.svelte';

	interface Props {
		/** The charts on screen; when none is chosen, all of these are saved. */
		charts: ChartState[];
		/** True if the gallery shows only one kind. */
		filtered?: boolean;
		theme: ChartTheme;
	}

	let { charts, filtered = false, theme }: Props = $props();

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
	<span class="count" data-testid="bulk-count">
		{#if selected.length > 0}
			{selected.length} 件を選択中
		{:else}
			{filtered ? '表示中の' : '全'}
			{charts.length} 件<span class="hint">（カードのチェックで絞れます）</span>
		{/if}
	</span>
	{#if selected.length > 0}
		<button
			type="button"
			class="ghost"
			onclick={() => {
				for (const chart of selected) chart.selected = false;
			}}
		>
			選択を解除
		</button>
	{/if}
	<span class="spacer"></span>
	<span role="status" class="message" data-testid="bulk-message">{message}</span>
	{#if running}
		<progress value={done} max={running.total} aria-label="保存の進み具合"></progress>
		<span class="progress">{done} / {running.total}</span>
		<button type="button" onclick={() => running?.stop.abort()}>中止</button>
	{/if}
	<label class="format">
		<span>形式</span>
		<select bind:value={format} disabled={running !== null}>
			{#each FORMATS as { value, label } (value)}
				<option {value}>{label}</option>
			{/each}
		</select>
	</label>
	{#if !running}
		<button type="button" class="primary" onclick={save}>
			<Icon name="download" />まとめて保存
		</button>
	{/if}
</div>

<style>
	.bulk {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
		padding: 0.625rem 0.75rem 0.625rem 1rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-m);
		background: var(--surface);
		box-shadow: var(--shadow-1);
		font-size: 0.875rem;
	}

	.count {
		font-weight: 600;
	}

	.hint {
		color: var(--muted);
		font-weight: 400;
	}

	.spacer {
		flex: 1;
	}

	.message,
	.progress {
		color: var(--muted);
		font-size: 0.8125rem;
	}

	.format {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;
		color: var(--muted);
	}

	progress {
		width: 8rem;
		height: 0.375rem;
	}
</style>
