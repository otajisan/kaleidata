<!-- Candidates that were not drawn, and why. Hidden by default (debug use). -->
<script lang="ts">
	import { KIND_LABELS } from '../charts/adapter';
	import { bindingText, reasonText } from '../charts/reasons';
	import type { Rejected, Schema } from '../spec';

	interface Props {
		rejected: Rejected[];
		schema: Schema;
	}

	let { rejected, schema }: Props = $props();
</script>

{#if rejected.length > 0}
	<details data-testid="rejected-list">
		<summary>表示できなかった候補（{rejected.length} 件）</summary>
		<ul>
			{#each rejected as item, i (i)}
				<li>
					{KIND_LABELS[item.kind]}（{bindingText(item, schema)}）: {reasonText(item, schema)}
				</li>
			{/each}
		</ul>
	</details>
{/if}

<style>
	details {
		margin-top: 1.5rem;
		font-size: 0.875rem;
	}

	ul {
		padding-left: 1.25rem;
	}
</style>
