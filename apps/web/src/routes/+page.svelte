<script lang="ts">
	import { onMount } from 'svelte';
	import { APP_NAME } from '#lib';
	import { connectCore } from '../lib/worker/client';

	let coreVersion = $state<string | null>(null);
	let failed = $state(false);

	onMount(() => {
		const core = connectCore();
		Promise.race([core.api.version(), core.failed])
			.then((v) => (coreVersion = v))
			.catch(() => (failed = true));
		return () => core.terminate();
	});
</script>

<svelte:head>
	<title>{APP_NAME}</title>
</svelte:head>

<main>
	<h1>{APP_NAME}</h1>
	<p>データをドロップすると、描けるグラフを一覧にします（開発中）。</p>
	<p data-testid="core-status">
		{#if failed}
			コアの読み込みに失敗しました。
		{:else if coreVersion}
			kaleidata-core {coreVersion}
		{:else}
			コアを読み込み中…
		{/if}
	</p>
</main>
