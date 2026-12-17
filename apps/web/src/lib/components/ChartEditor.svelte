<!--
  Form that edits one chart (ADR-0021). Text typed here is user data: it is
  only ever shown as text.
-->
<script lang="ts">
	import { AGGREGATE_LABELS } from '../charts/adapter';
	import type { ChartState, Rebuild } from '../charts/chart-state.svelte';
	import {
		aggregateChoices,
		bindColumn,
		chooseAggregate,
		COLUMN_FIELDS,
		columnChoices
	} from '../charts/edit';
	import { reasonText } from '../charts/reasons';
	import type { ChartTheme } from '../charts/themes';
	import type { Aggregate, Schema } from '../spec';

	interface Props {
		chart: ChartState;
		schema: Schema;
		theme: ChartTheme;
		rebuild: Rebuild;
	}

	let { chart, schema, theme, rebuild }: Props = $props();

	const id = $props.id();
	const kind = $derived(chart.spec.kind);
	const hasAxes = $derived(kind !== 'pie' && kind !== 'treemap');
	const hasLegend = $derived(
		(kind === 'bar' || kind === 'line') && chart.spec.encodings.some((e) => e.channel === 'color')
	);
	// A heat map shows a quantity with the ramp of the theme, not the palette.
	const hasPalette = $derived(kind !== 'heatmap');
	const aggregates = $derived(aggregateChoices(kind, chart.binding));
	const first = $derived(chart.look.color % theme.palette.length);
</script>

<form
	class="editor"
	data-testid="chart-editor"
	aria-busy={chart.busy}
	onsubmit={(event) => event.preventDefault()}
>
	<fieldset>
		<legend>データ</legend>
		{#each COLUMN_FIELDS[kind] as field (field.channel)}
			<label>
				{field.label}
				<select
					value={chart.binding.channels[field.channel]?.toString() ?? ''}
					onchange={(event) => {
						const value = event.currentTarget.value;
						const column = value === '' ? undefined : Number(value);
						void chart.changeData(bindColumn(kind, chart.binding, field.channel, column), rebuild);
					}}
				>
					{#if field.none}
						<option value="">（{field.none}）</option>
					{/if}
					{#each columnChoices(field, schema) as column (column.index)}
						<option value={column.index.toString()}>{column.name}</option>
					{/each}
				</select>
			</label>
		{/each}
		{#if aggregates.length > 0}
			<label>
				集計
				<select
					value={chart.binding.aggregate ?? ''}
					onchange={(event) => {
						const aggregate = (event.currentTarget.value || undefined) as Aggregate | undefined;
						void chart.changeData(chooseAggregate(chart.binding, aggregate), rebuild);
					}}
				>
					<option value="">自動</option>
					{#each aggregates as aggregate (aggregate)}
						<option value={aggregate}>{AGGREGATE_LABELS[aggregate]}</option>
					{/each}
				</select>
			</label>
		{/if}
		<div aria-live="polite" data-testid="edit-problem">
			{#if chart.problem?.type === 'rejected'}
				<p class="problem">
					この指定では描けないため、前のグラフのままです。{reasonText(
						chart.problem.reason,
						schema
					)}。
				</p>
			{:else if chart.problem}
				<p class="problem">
					元のデータがメモリに残っていません。もう一度ファイルを読み込んでください。
				</p>
			{/if}
		</div>
	</fieldset>

	<fieldset>
		<legend>見た目</legend>
		<label>
			タイトル
			<input
				type="text"
				value={chart.look.title}
				placeholder={chart.automaticTitle}
				oninput={(event) => chart.changeLook({ title: event.currentTarget.value })}
			/>
		</label>
		{#if hasAxes}
			<label>
				横軸の名前
				<input
					type="text"
					value={chart.look.xName}
					placeholder="自動"
					onchange={(event) => chart.changeLook({ xName: event.currentTarget.value })}
				/>
			</label>
			<label>
				縦軸の名前
				<input
					type="text"
					value={chart.look.yName}
					placeholder="自動"
					onchange={(event) => chart.changeLook({ yName: event.currentTarget.value })}
				/>
			</label>
		{/if}
		{#if hasLegend}
			<label class="inline">
				<input
					type="checkbox"
					checked={chart.look.legend}
					onchange={(event) => chart.changeLook({ legend: event.currentTarget.checked })}
				/>
				凡例を出す
			</label>
		{/if}
		{#if hasPalette}
			<div class="colors" role="radiogroup" aria-label="最初の色">
				最初の色
				{#each theme.palette as color, i (i)}
					<input
						type="radio"
						name="{id}-color"
						aria-label="{i + 1} 番目の色"
						checked={i === first}
						style:background-color={color}
						onchange={() => chart.changeLook({ color: i })}
					/>
				{/each}
			</div>
		{/if}
	</fieldset>

	<p class="note">JSON で保存すると、データの編集だけが入り、見た目の編集は入りません。</p>
	<button type="button" disabled={!chart.edited} onclick={() => chart.reset()}>元に戻す</button>
</form>

<style>
	.editor {
		margin-top: 0.75rem;
		font-size: 0.8125rem;
	}

	fieldset {
		margin: 0 0 0.5rem;
		padding: 0.5rem;
		border: 1px solid var(--border);
		border-radius: 6px;
		min-width: 0;
	}

	label {
		display: grid;
		grid-template-columns: 6rem minmax(0, 1fr);
		align-items: center;
		gap: 0.5rem;
		margin-bottom: 0.375rem;
	}

	label.inline {
		display: flex;
	}

	select,
	input[type='text'] {
		min-width: 0;
		width: 100%;
		box-sizing: border-box;
	}

	.colors {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.375rem;
	}

	.colors input {
		appearance: none;
		width: 1.5rem;
		height: 1.5rem;
		margin: 0;
		border: 2px solid var(--surface);
		border-radius: 50%;
		cursor: pointer;
	}

	.colors input:checked {
		outline: 2px solid var(--text);
	}

	.colors input:focus-visible {
		outline: 3px solid var(--accent);
	}

	.problem {
		margin: 0.25rem 0 0;
		color: var(--danger);
	}

	.note {
		margin: 0 0 0.5rem;
		color: var(--muted);
	}
</style>
