<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { APP_NAME } from '#lib';
	import FileDrop from '../lib/components/FileDrop.svelte';
	import Gallery from '../lib/components/Gallery.svelte';
	import type { Rebuild } from '../lib/charts/chart-state.svelte';
	import { THEME_LABELS, THEME_NAMES, THEMES, type ThemeName } from '../lib/charts/themes';
	import { LOAD_ERROR_MESSAGES, refuseFile, type LoadErrorKind } from '../lib/file-input';
	import type { Analysis } from '../lib/spec';
	import { CoreClient } from '../lib/worker/client';

	type LoadState =
		| { status: 'idle' }
		| { status: 'loading'; fileName: string }
		| { status: 'error'; kind: LoadErrorKind }
		| { status: 'done'; fileName: string; analysis: Analysis; hasInvalidBytes: boolean };

	let coreVersion = $state<string | null>(null);
	let coreFailed = $state(false);
	// Raw: it is only ever replaced, and proxies of the analysis could not be
	// sent back to the worker.
	let load = $state.raw<LoadState>({ status: 'idle' });

	let theme = $state<ThemeName>('light');

	$effect(() => {
		document.documentElement.dataset.theme = theme;
	});

	const client = new CoreClient();
	const rebuild: Rebuild = (kind, binding) => client.rebuild(kind, binding);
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
		// Start the worker and load everything that is imported lazily now, so
		// that no request is made once a file is loaded.
		void showVersion();
		import('../lib/charts/echarts').catch(() => {});
		import('../lib/charts/render').catch(() => {});
		import('../lib/html').catch(() => {});
		import('../lib/bulk').catch(() => {});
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
	<p>データをドロップすると、そのデータで描けるグラフを一覧にします。</p>

	<label class="theme">
		テーマ
		<select bind:value={theme} data-testid="theme">
			{#each THEME_NAMES as name (name)}
				<option value={name}>{THEME_LABELS[name]}</option>
			{/each}
		</select>
	</label>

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
			<Gallery analysis={load.analysis} theme={THEMES[theme]} {rebuild} />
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
		<p>
			<!-- A new tab, so that the loaded data is not lost. SvelteKit does not
			     preload such links on hover, which would be a request after loading. -->
			<a href={resolve('privacy/')} target="_blank" rel="noopener">プライバシーポリシー</a>
			<!-- Written by the build (licenses-plugin.ts), so `pnpm dev` does not have it. -->
			<a href="{resolve('/')}licenses.txt" target="_blank" rel="external noopener">ライセンス</a>
		</p>
	</footer>
</main>

<style>
	.theme {
		display: inline-block;
		margin-bottom: 1rem;
	}
</style>
