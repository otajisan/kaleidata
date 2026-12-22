<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { APP_NAME } from '#lib';
	import AppHeader from '../lib/components/AppHeader.svelte';
	import FileDrop from '../lib/components/FileDrop.svelte';
	import Gallery from '../lib/components/Gallery.svelte';
	import Icon from '../lib/components/Icon.svelte';
	import Kaleidoscope from '../lib/components/Kaleidoscope.svelte';
	import ThemeSwitch from '../lib/components/ThemeSwitch.svelte';
	import type { Rebuild } from '../lib/charts/chart-state.svelte';
	import { THEMES, type ThemeName } from '../lib/charts/themes';
	import { LOAD_ERROR_MESSAGES, refuseFile, type LoadErrorKind } from '../lib/file-input';
	import { sampleFile } from '../lib/sample';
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
	// False until the OS setting is read, so that the page never says light
	// for a moment on a dark OS (theme.css follows the OS until then).
	let themeKnown = $state(false);

	$effect(() => {
		if (themeKnown) document.documentElement.dataset.theme = theme;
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
		// The OS setting picks the first theme; the choice is not stored (ADR-0026).
		// Set here, not when the state is made, so that the prerendered page and
		// the hydrated one agree. Until then, theme.css follows the OS too.
		if (matchMedia('(prefers-color-scheme: dark)').matches) theme = 'dark';
		themeKnown = true;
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
	<title>{APP_NAME} — データを落とすと、描けるグラフがぜんぶ並ぶ</title>
</svelte:head>

<AppHeader home>
	<ThemeSwitch bind:value={theme} />
</AppHeader>

<main>
	{#if load.status !== 'done'}
		<section class="hero">
			<div class="intro">
				<p class="eyebrow">
					<Icon name="lock" size={14} />ブラウザで完結する、オープンソースの可視化ツール
				</p>
				<h2>
					<span class="phrase">データを落とすと、</span><br /><span class="phrase">
						<span class="gradient">描けるグラフ</span>が
					</span><span class="phrase">ぜんぶ並ぶ。</span>
				</h2>
				<p class="lede">
					CSV・TSV・JSON
					をドロップするだけ。列の型を読み取り、そのデータで成り立つグラフを網羅的に作って一覧にします。気に入ったものを選んで、画像や
					HTML で書き出せます。
				</p>
				<FileDrop {onfile} disabled={load.status === 'loading'} />
				<div class="try">
					<button
						type="button"
						class="ghost"
						disabled={load.status === 'loading'}
						onclick={() => onfile(sampleFile())}
					>
						<Icon name="sparkle" />サンプルデータで試す
					</button>
					<span class="muted">架空のカフェの売上（240 行）</span>
				</div>
			</div>
			<div class="visual">
				<div class="halo"></div>
				<Kaleidoscope busy={load.status === 'loading'} />
			</div>
		</section>
	{/if}

	<section class="status" aria-live="polite" data-testid="load-status">
		{#if load.status === 'loading'}
			<div class="loading">
				<span class="spinner"></span>
				<p><strong>{load.fileName}</strong> を読み込んでいます…</p>
				<button type="button" onclick={cancel}>中止</button>
			</div>
			<div class="skeletons" aria-hidden="true">
				{#each { length: 6 }, i (i)}
					<div class="skeleton"></div>
				{/each}
			</div>
		{:else if load.status === 'error'}
			<p class="alert" role="alert" data-testid="load-error">
				<Icon name="alert" size={18} />{LOAD_ERROR_MESSAGES[load.kind]}
			</p>
		{:else if load.status === 'done'}
			<div class="summary">
				<p data-testid="load-summary">
					<span class="file"><Icon name="file" />{load.fileName}</span>
					<span class="stat">
						{load.analysis.schema.row_count} 行 × {load.analysis.schema.columns.length} 列
					</span>
					<span class="stat accent">グラフの候補 {load.analysis.specs.length} 件</span>
				</p>
				<FileDrop {onfile} compact />
			</div>
			{#if load.hasInvalidBytes}
				<p class="warning">一部の文字を読み取れなかったため、「�」に置き換えました。</p>
			{/if}
			<Gallery analysis={load.analysis} theme={THEMES[theme]} {rebuild} />
		{/if}
	</section>

	{#if load.status !== 'done'}
		<ul class="features">
			<li>
				<span class="tone-1"><Icon name="grid" size={18} /></span>
				<strong>表現できるものだけ</strong>
				棒・折れ線・散布図・ヒートマップなど、データで成り立つグラフだけを並べます。
			</li>
			<li>
				<span class="tone-2"><Icon name="lock" size={18} /></span>
				<strong>データを預からない</strong>
				読み込みも集計もこのブラウザの中だけ。ファイルはどこにも送信しません。
			</li>
			<li>
				<span class="tone-4"><Icon name="download" size={18} /></span>
				<strong>そのまま使える書き出し</strong>
				PNG・SVG・オフラインで開ける HTML・JSON。まとめて zip にもできます。
			</li>
		</ul>
	{/if}
</main>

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
	<p class="links">
		<!-- A new tab, so that the loaded data is not lost. SvelteKit does not
		     preload such links on hover, which would be a request after loading. -->
		<a href={resolve('privacy/')} target="_blank" rel="noopener">プライバシーポリシー</a>
		<!-- Written by the build (licenses-plugin.ts), so `pnpm dev` does not have it. -->
		<a href="{resolve('/')}licenses.txt" target="_blank" rel="external noopener">ライセンス</a>
		<!-- Only a link: no script, image or widget of the sponsor site (ADR-0029). -->
		<a
			href="https://github.com/sponsors/otajisan"
			target="_blank"
			rel="external noopener noreferrer"
		>
			開発を支援
		</a>
	</p>
</footer>

<style>
	main,
	footer {
		max-width: 90rem;
		margin: 0 auto;
		padding: 0 clamp(1rem, 4vw, 2.5rem);
	}

	main {
		min-height: calc(100vh - 9rem);
	}

	/* Hero */

	.hero {
		display: grid;
		grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
		align-items: center;
		gap: clamp(2rem, 5vw, 5rem);
		padding: clamp(2rem, 6vw, 5rem) 0 2rem;
	}

	.eyebrow {
		display: inline-flex;
		align-items: center;
		gap: 0.375rem;
		margin: 0 0 1.25rem;
		padding: 0.25rem 0.75rem;
		border: 1px solid var(--border);
		border-radius: 999px;
		background: var(--surface);
		color: var(--muted);
		font-size: 0.8125rem;
		font-weight: 600;
	}

	h2 {
		margin: 0 0 1rem;
		font-size: clamp(2rem, 4.6vw, 3.5rem);
		font-weight: 800;
		line-height: 1.2;
		letter-spacing: -0.03em;
	}

	/* Lines break between phrases, never inside one. */
	.phrase {
		display: inline-block;
	}

	.gradient {
		background: linear-gradient(
			100deg,
			var(--kaleido-1),
			var(--kaleido-5) 35%,
			var(--kaleido-4) 70%,
			var(--kaleido-3)
		);
		background-clip: text;
		-webkit-background-clip: text;
		color: transparent;
	}

	.lede {
		max-width: 36rem;
		margin: 0 0 2rem;
		color: var(--muted);
		font-size: 1.0625rem;
		line-height: 1.8;
	}

	.try {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.25rem 0.75rem;
		margin-top: 1rem;
	}

	.try button {
		color: var(--accent);
	}

	.muted {
		color: var(--muted);
		font-size: 0.8125rem;
	}

	.visual {
		position: relative;
		width: min(100%, 30rem);
		aspect-ratio: 1;
		justify-self: center;
	}

	.halo {
		position: absolute;
		inset: 8%;
		border-radius: 50%;
		background: conic-gradient(
			var(--kaleido-1),
			var(--kaleido-2),
			var(--kaleido-3),
			var(--kaleido-4),
			var(--kaleido-5),
			var(--kaleido-6),
			var(--kaleido-1)
		);
		filter: blur(48px);
		opacity: 0.35;
	}

	.visual :global(.kaleidoscope) {
		position: relative;
		filter: drop-shadow(0 12px 32px rgb(0 0 0 / 12%));
	}

	/* Status */

	.status {
		padding-bottom: 1rem;
	}

	.loading {
		display: flex;
		align-items: center;
		gap: 0.75rem;
		margin: 1rem 0 1.25rem;
	}

	.loading p {
		margin: 0;
	}

	.spinner {
		width: 1.125rem;
		height: 1.125rem;
		border: 2px solid var(--border);
		border-top-color: var(--accent);
		border-radius: 50%;
		animation: spin 0.8s linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	.skeletons {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(100%, 380px), 1fr));
		gap: 1.25rem;
	}

	.skeleton {
		height: 22rem;
		border-radius: var(--radius-l);
		background: linear-gradient(
				100deg,
				transparent 30%,
				color-mix(in srgb, var(--surface) 70%, transparent) 50%,
				transparent 70%
			)
			var(--surface-2);
		background-size: 250% 100%;
		animation: shimmer 1.4s ease-in-out infinite;
	}

	@keyframes shimmer {
		from {
			background-position: 100% 0;
		}
		to {
			background-position: 0 0;
		}
	}

	.alert {
		display: flex;
		align-items: flex-start;
		gap: 0.5rem;
		margin: 1rem 0;
		padding: 0.875rem 1rem;
		border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
		border-radius: var(--radius-m);
		background: var(--danger-soft);
		color: var(--danger);
		font-weight: 600;
	}

	.summary {
		display: grid;
		grid-template-columns: minmax(0, 1fr) minmax(0, 32rem);
		align-items: center;
		gap: 1rem 2rem;
		padding: 2rem 0 1.5rem;
	}

	.summary p {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
		margin: 0;
	}

	.file {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;
		min-width: 0;
		font-size: 1.5rem;
		font-weight: 750;
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}

	.stat {
		padding: 0.125rem 0.625rem;
		border: 1px solid var(--border);
		border-radius: 999px;
		background: var(--surface);
		color: var(--muted);
		font-size: 0.8125rem;
		font-weight: 600;
	}

	.stat.accent {
		border-color: transparent;
		background: var(--accent-soft);
		color: var(--accent);
	}

	.warning {
		margin: 0 0 1rem;
		color: var(--muted);
		font-size: 0.875rem;
	}

	/* Features */

	.features {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
		gap: 1rem;
		margin: 1rem 0 4rem;
		padding: 0;
		list-style: none;
	}

	.features li {
		display: flex;
		flex-direction: column;
		gap: 0.375rem;
		padding: 1.25rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-l);
		background: var(--surface);
		color: var(--muted);
		font-size: 0.875rem;
	}

	.features span {
		display: grid;
		place-items: center;
		width: 2.25rem;
		height: 2.25rem;
		margin-bottom: 0.375rem;
		border-radius: var(--radius-s);
		background: color-mix(in srgb, var(--tone) 16%, transparent);
		color: var(--tone);
	}

	.features strong {
		color: var(--text);
		font-size: 0.9375rem;
	}

	/* Footer */

	footer {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0.5rem 1.5rem;
		margin-top: 2rem;
		padding-top: 1.5rem;
		padding-bottom: 2rem;
		border-top: 1px solid var(--border);
		color: var(--muted);
		font-size: 0.75rem;
	}

	footer p {
		margin: 0;
	}

	.links {
		display: flex;
		gap: 1.25rem;
	}

	.links a {
		color: inherit;
	}

	@media (max-width: 56rem) {
		.hero {
			grid-template-columns: minmax(0, 1fr);
			padding-top: 1.5rem;
		}

		.visual {
			order: -1;
			width: min(60%, 16rem);
		}

		.summary {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
