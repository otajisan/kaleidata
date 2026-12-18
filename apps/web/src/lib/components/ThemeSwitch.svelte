<!-- Segmented control for the theme of the page and the charts (ADR-0019, ADR-0026). -->
<script lang="ts">
	import { THEME_LABELS, THEME_NAMES, type ThemeName } from '../charts/themes';

	interface Props {
		value: ThemeName;
	}

	let { value = $bindable() }: Props = $props();
	const id = $props.id();
</script>

<div class="switch" role="radiogroup" aria-label="テーマ" data-testid="theme">
	{#each THEME_NAMES as name (name)}
		<label class:checked={value === name}>
			<input type="radio" name="{id}-theme" value={name} bind:group={value} />
			{THEME_LABELS[name]}
		</label>
	{/each}
</div>

<style>
	.switch {
		display: inline-flex;
		padding: 3px;
		border: 1px solid var(--border);
		border-radius: 999px;
		background: var(--surface-2);
		font-size: 0.8125rem;
	}

	label {
		position: relative;
		padding: 0.25rem 0.75rem;
		border-radius: 999px;
		color: var(--muted);
		font-weight: 600;
		white-space: nowrap;
		cursor: pointer;
		transition:
			background-color 0.15s,
			color 0.15s;
	}

	label:hover {
		color: var(--text);
	}

	label.checked {
		background: var(--surface);
		color: var(--text);
		box-shadow: var(--shadow-1);
	}

	/* Hidden but still focusable and named by its label. */
	input {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		margin: 0;
		opacity: 0;
		cursor: pointer;
	}

	label:has(input:focus-visible) {
		outline: 2px solid var(--accent);
		outline-offset: 1px;
	}
</style>
