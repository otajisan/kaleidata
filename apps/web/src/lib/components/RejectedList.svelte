<!--
	Candidates that were not drawn, and why, grouped by kind of chart. Hidden by
	default (debug use). Column names are user data: they are shown as text only.
-->
<script lang="ts">
	import { KIND_LABELS } from '../charts/adapter';
	import {
		bindingText,
		groupByKind,
		omittedText,
		reasonText,
		summaryText
	} from '../charts/reasons';
	import type { Omitted, Rejected, Schema } from '../spec';

	interface Props {
		rejected: Rejected[];
		omitted: Omitted[];
		schema: Schema;
	}

	let { rejected, omitted, schema }: Props = $props();

	const groups = $derived(groupByKind(rejected, omitted));
</script>

{#if groups.length > 0}
	<details data-testid="rejected-list">
		<summary>{summaryText(rejected, omitted)}</summary>
		{#each groups as group (group.kind)}
			<section data-testid="rejected-group" data-kind={group.kind}>
				<h3>{KIND_LABELS[group.kind]}（{group.rejected.length} 件）</h3>
				{#if group.rejected.length > 0}
					<ul>
						{#each group.rejected as item, i (i)}
							<li>{bindingText(item, schema)} — {reasonText(item.reason, schema)}</li>
						{/each}
					</ul>
				{/if}
				{#if group.omitted}
					<p data-testid="omitted">{omittedText(group.omitted)}</p>
				{/if}
			</section>
		{/each}
	</details>
{/if}

<style>
	details {
		margin-top: 1.5rem;
		font-size: 0.875rem;
	}

	h3 {
		margin: 1rem 0 0.25rem;
		font-size: 0.875rem;
	}

	ul {
		margin: 0;
		padding-left: 1.25rem;
	}

	p {
		margin: 0.25rem 0 0;
		color: var(--muted);
	}
</style>
