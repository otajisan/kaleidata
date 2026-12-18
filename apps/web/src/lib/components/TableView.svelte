<!-- A table spec as an HTML table. Every cell is rendered as text. -->
<script lang="ts">
	import { label } from '../charts/adapter';
	import type { ChartSpec } from '../spec';

	interface Props {
		spec: ChartSpec;
		/** Most rows shown in the card. */
		maxRows?: number;
	}

	let { spec, maxRows = 100 }: Props = $props();

	const total = $derived(spec.data.columns[0]?.length ?? 0);
	const rows = $derived(Math.min(total, maxRows));
</script>

<div class="table">
	<div class="scroll">
		<table>
			<thead>
				<tr>
					{#each spec.data.fields as name, i (i)}
						<th scope="col">{name}</th>
					{/each}
				</tr>
			</thead>
			<tbody>
				{#each { length: rows }, row (row)}
					<tr>
						{#each spec.data.columns as column, i (i)}
							<td>{label(column[row] ?? null)}</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	{#if total > rows}
		<p class="note">先頭 {rows.toLocaleString('ja-JP')} 行を表示しています。</p>
	{/if}
</div>

<style>
	/* The note stays inside the card, below the rows that scroll. */
	.table {
		display: flex;
		flex-direction: column;
		height: 100%;
	}

	.scroll {
		overflow: auto;
		flex: 1;
		min-height: 0;
		border: 1px solid var(--border);
		border-radius: var(--radius-m);
	}

	table {
		border-collapse: collapse;
		font-size: 0.8125rem;
	}

	th,
	td {
		border-bottom: 1px solid var(--border);
		padding: 0.375rem 0.75rem;
		text-align: left;
		white-space: nowrap;
	}

	th {
		position: sticky;
		top: 0;
		background: var(--surface-2);
		color: var(--muted);
		font-size: 0.75rem;
		font-weight: 600;
	}

	tbody tr:last-child td {
		border-bottom: 0;
	}

	tbody tr:hover td {
		background: var(--accent-soft);
	}

	.note {
		margin: 0.25rem 0 0;
		color: var(--muted);
		font-size: 0.75rem;
	}
</style>
