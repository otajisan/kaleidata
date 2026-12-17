<!--
  Drop zone and file picker. Hands the chosen File to `onfile` without
  reading it: the caller passes its bytes straight to the worker.
-->
<script lang="ts">
	import { ACCEPT_ATTRIBUTE, MAX_FILE_BYTES } from '../file-input';

	interface Props {
		/** Called with the first file dropped or chosen. */
		onfile: (file: File) => void;
		/** Disables the picker (for example while loading). */
		disabled?: boolean;
	}

	let { onfile, disabled = false }: Props = $props();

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
	class:dragging
	role="region"
	aria-label="ファイルのドロップ先"
	data-testid="drop-zone"
	{ondragover}
	ondragleave={() => (dragging = false)}
	{ondrop}
>
	<p>CSV・TSV・JSON・NDJSON のファイルをここにドロップしてください。</p>
	<button type="button" {disabled} onclick={() => input?.click()}>ファイルを選ぶ</button>
	<input
		bind:this={input}
		type="file"
		accept={ACCEPT_ATTRIBUTE}
		hidden
		{disabled}
		{onchange}
		data-testid="file-input"
	/>
	<p class="note">
		{maxMegabytes} MB まで。ファイルはこのブラウザの中だけで処理し、どこにも送信しません。
	</p>
</div>

<style>
	.drop-zone {
		border: 2px dashed var(--muted);
		border-radius: 8px;
		padding: 2rem;
		text-align: center;
	}

	.dragging {
		border-color: var(--accent);
		background: var(--accent-soft);
	}

	.note {
		color: var(--muted);
		font-size: 0.875rem;
	}
</style>
