<!--
  Bar at the top of every page: the logo and name, and whatever the page puts
  on the right. The name is the page's h1 only on the main page.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import { APP_NAME } from '#lib';
	import Kaleidoscope from './Kaleidoscope.svelte';

	interface Props {
		/** True on the main page, where the name is the h1. */
		home?: boolean;
		children?: Snippet;
	}

	let { home = false, children }: Props = $props();
</script>

<header class="bar">
	<div class="inner">
		{#if home}
			<div class="brand">
				<span class="logo"><Kaleidoscope spin={false} /></span>
				<h1>{APP_NAME}</h1>
			</div>
		{:else}
			<a class="brand" href={resolve('/')}>
				<span class="logo"><Kaleidoscope spin={false} /></span>
				<span class="name">{APP_NAME}</span>
			</a>
		{/if}
		{@render children?.()}
	</div>
</header>

<style>
	.bar {
		position: sticky;
		top: 0;
		z-index: 10;
		border-bottom: 1px solid var(--border);
		background: color-mix(in srgb, var(--page) 82%, transparent);
		backdrop-filter: saturate(1.6) blur(12px);
	}

	.inner {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
		max-width: 90rem;
		height: 3.5rem;
		margin: 0 auto;
		padding: 0 clamp(1rem, 4vw, 2.5rem);
	}

	.brand {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		color: inherit;
		text-decoration: none;
	}

	.logo {
		width: 1.75rem;
		height: 1.75rem;
	}

	h1,
	.name {
		margin: 0;
		font-size: 1.0625rem;
		font-weight: 750;
		letter-spacing: -0.02em;
	}
</style>
