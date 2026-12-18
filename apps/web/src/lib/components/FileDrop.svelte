<!--
  Drop zone and file picker. Hands the chosen File to `onfile` without
  reading it: the caller passes its bytes straight to the worker.
-->
<script lang="ts">
	import { ACCEPT_ATTRIBUTE, MAX_FILE_BYTES } from '../file-input';
	import Icon from './Icon.svelte';

	interface Props {
		/** Called with the first file dropped or chosen. */
		onfile: (file: File) => void;
		/** Disables the picker (for example while loading). */
		disabled?: boolean;
		/** A single row, for when a file is already shown. */
		compact?: boolean;
	}

	let { onfile, disabled = false, compact = false }: Props = $props();

	const FORMATS = ['CSV', 'TSV', 'JSON', 'NDJSON'];

	let input: HTMLInputElement | undefined = $state();
	let dragging = $state(false);

	const maxMegabytes = MAX_FILE_BYTES / (1024 * 1024);

	function pick(files: FileList | null | undefined) {
		const file = files?.[0];
		if (file) onfile(file);
	}

	function ondragover(event: DragEvent) {
		// Needed for the drop event to fire.
		event.preventDefault();
		if (event.dataTransfer) event.dataTransfer.dropEffect = disabled ? 'none' : 'copy';
		dragging = !disabled;
	}

	function ondrop(event: DragEvent) {
		// Stop the browser from opening the file.
		event.preventDefault();
		dragging = false;
		if (!disabled) pick(event.dataTransfer?.files);
	}

	function onchange() {
		pick(input?.files);
		// Allow choosing the same file again.
		if (input) input.value = '';
	}
</script>

<!-- The zone only receives drops; the button is the keyboard and pointer control. -->
<div
	class="drop-zone"
	class:compact
	class:dragging
	role="region"
	aria-label="ファイルのドロップ先"
	data-testid="drop-zone"
	{ondragover}
	ondragleave={() => (dragging = false)}
	{ondrop}
>
	<span class="badge"><Icon name="upload" size={compact ? 18 : 26} /></span>
	<div class="text">
		<p class="lead">
			{compact ? '別のファイルをここにドロップ' : 'ここにファイルをドロップ'}
		</p>
		<p class="note">
			{#if !compact}
				<span class="formats">
					{#each FORMATS as format (format)}<span class="format">{format}</span>{/each}
				</span>
			{/if}
			{maxMegabytes} MB まで。ファイルはこのブラウザの中だけで処理し、どこにも送信しません。
		</p>
	</div>
	<button type="button" class={compact ? '' : 'primary'} {disabled} onclick={() => input?.click()}>
		ファイルを選ぶ
	</button>
	<input
		bind:this={input}
		type="file"
		accept={ACCEPT_ATTRIBUTE}
		hidden
		{disabled}
		{onchange}
		data-testid="file-input"
	/>
</div>

<style>
	.drop-zone {
		position: relative;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.75rem;
		padding: 2.5rem 1.5rem;
		border: 1.5px dashed var(--border);
		border-radius: var(--radius-l);
		background:
			radial-gradient(120% 140% at 50% 0%, var(--accent-soft), transparent 70%), var(--surface);
		text-align: center;
		transition:
			border-color 0.2s,
			box-shadow 0.2s,
			transform 0.2s;
	}

	.drop-zone:hover {
		border-color: var(--muted);
	}

	.dragging,
	.dragging:hover {
		border-color: var(--accent);
		border-style: solid;
		box-shadow: 0 0 0 6px var(--glow);
		transform: scale(1.01);
	}

	.badge {
		display: grid;
		place-items: center;
		width: 3.5rem;
		height: 3.5rem;
		border-radius: 50%;
		background: var(--accent-soft);
		color: var(--accent);
	}

	.lead {
		margin: 0;
		font-size: 1.125rem;
		font-weight: 700;
	}

	.note {
		margin: 0.375rem 0 0;
		color: var(--muted);
		font-size: 0.8125rem;
	}

	.formats {
		display: flex;
		justify-content: center;
		gap: 0.375rem;
		margin-bottom: 0.625rem;
	}

	.format {
		padding: 0.0625rem 0.5rem;
		border: 1px solid var(--border);
		border-radius: 999px;
		background: var(--surface);
		color: var(--text);
		font-size: 0.75rem;
		font-weight: 600;
		letter-spacing: 0.02em;
	}

	.compact {
		flex-direction: row;
		gap: 0.875rem;
		padding: 0.75rem 1rem;
		border-radius: var(--radius-m);
		text-align: left;
	}

	.compact .badge {
		width: 2.25rem;
		height: 2.25rem;
	}

	.compact .text {
		flex: 1;
		min-width: 0;
	}

	.compact .lead {
		font-size: 0.9375rem;
	}

	.compact .note {
		margin: 0;
		font-size: 0.75rem;
	}

	@media (max-width: 40rem) {
		.compact {
			flex-wrap: wrap;
		}
	}
</style>
