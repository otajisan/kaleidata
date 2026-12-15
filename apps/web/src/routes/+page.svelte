<script lang="ts">
	import { onMount } from 'svelte';
	import { APP_NAME } from '#lib';
	import FileDrop from '../lib/components/FileDrop.svelte';
	import { LOAD_ERROR_MESSAGES, refuseFile, type LoadErrorKind } from '../lib/file-input';
	import type { Analysis } from '../lib/spec';
	import { CoreClient } from '../lib/worker/client';

	type LoadState =
		| { status: 'idle' }
		| { status: 'loading'; fileName: string }
		| { status: 'error'; kind: LoadErrorKind }
		| { status: 'done'; fileName: string; analysis: Analysis; hasInvalidBytes: boolean };

	const KIND_LABELS: Record<string, string> = {
		table: 'テーブル',
		bar: '棒グラフ',
		line: '折れ線グラフ',
		scatter: '散布図',
		pie: '円グラフ',
		heatmap: 'ヒートマップ'
	};

	let coreVersion = $state<string | null>(null);
	let coreFailed = $state(false);
	let load = $state<LoadState>({ status: 'idle' });

	const client = new CoreClient();
	// Each load gets a number; results of older loads are ignored.
	let current = 0;

	/** Shows the core version, starting the worker if needed. */
	async function showVersion() {
		const result = await client.version();
		if (result.status === 'ok') {
			coreVersion = result.version;
			coreFailed = false;
		} else if (result.status === 'failed') {
			coreFailed = true;
		}
	}

	onMount(() => {
		// Starts the worker now, so that loading a file needs no further requests.
		void showVersion();
		return () => client.terminate();
	});

	async function onfile(file: File) {
		const id = ++current;
		const refusal = refuseFile(file);
		if (refusal) {
			load = { status: 'error', kind: refusal };
			return;
		}
		load = { status: 'loading', fileName: file.name };
		let buffer: ArrayBuffer;
		try {
			buffer = await file.arrayBuffer();
		} catch {
			if (id === current) load = { status: 'error', kind: 'internal' };
			return;
		}
		if (id !== current) return;
		const result = await client.analyze(buffer);
		if (id !== current) return;
		if (result.status === 'ok') {
			// The worker works, whatever an earlier start-up attempt said.
			coreFailed = false;
			if (coreVersion === null) void showVersion();
			load = {
				status: 'done',
				fileName: file.name,
				analysis: result.analysis,
				hasInvalidBytes: result.hasInvalidBytes
			};
		} else if (result.kind === 'cancelled') {
			load = { status: 'idle' };
		} else {
			load = { status: 'error', kind: result.kind };
		}
	}

	function preventDefault(event: DragEvent) {
		event.preventDefault();
	}

	function cancel() {
		current++;
		client.terminate();
		load = { status: 'idle' };
	}
</script>

<!-- A file dropped outside the zone must not make the browser open it. -->
<svelte:window ondragover={preventDefault} ondrop={preventDefault} />

<svelte:head>
	<title>{APP_NAME}</title>
</svelte:head>

<main>
	<h1>{APP_NAME}</h1>
	<p>データをドロップすると、描けるグラフを一覧にします（開発中）。</p>

	<FileDrop {onfile} disabled={load.status === 'loading'} />

	<section aria-live="polite" data-testid="load-status">
		{#if load.status === 'loading'}
			<p>{load.fileName} を読み込んでいます…</p>
			<button type="button" onclick={cancel}>中止</button>
		{:else if load.status === 'error'}
			<p role="alert" data-testid="load-error">{LOAD_ERROR_MESSAGES[load.kind]}</p>
		{:else if load.status === 'done'}
			<p data-testid="load-summary">
				{load.fileName}: {load.analysis.schema.row_count} 行 × {load.analysis.schema.columns.length} 列、グラフの候補
				{load.analysis.specs.length} 件
			</p>
			{#if load.hasInvalidBytes}
				<p>一部の文字を読み取れなかったため、「�」に置き換えました。</p>
			{/if}
			<!-- Placeholder until the gallery (#30). Names are rendered as text. -->
			<ul data-testid="spec-list">
				{#each load.analysis.specs as spec, i (i)}
					<li>{KIND_LABELS[spec.kind] ?? spec.kind}: {spec.data.fields.join(' / ')}</li>
				{/each}
			</ul>
		{/if}
	</section>

	<footer>
		<p data-testid="core-status">
			{#if coreFailed}
				コアの読み込みに失敗しました。
			{:else if coreVersion}
				kaleidata-core {coreVersion}
			{:else}
				コアを読み込み中…
			{/if}
		</p>
	</footer>
</main>
