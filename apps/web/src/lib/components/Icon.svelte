<!--
  A small line icon. Decorative: the control that holds it carries the name.
  Drawn here so that no icon font or file is loaded (ADR-0026).
-->
<script lang="ts" module>
	const PATHS = {
		upload: ['M12 15V4', 'm7 9 5-5 5 5', 'M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3'],
		download: ['M12 4v11', 'm7 10 5 5 5-5', 'M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3'],
		edit: ['M4 20h4L19 9l-4-4L4 16v4z', 'm13 7 4 4'],
		lock: ['M6 11h12v9H6z', 'M8.5 11V8a3.5 3.5 0 0 1 7 0v3'],
		file: ['M6 3h8l4 4v14H6z', 'M14 3v4h4'],
		sparkle: [
			'M12 3v4',
			'M12 17v4',
			'M3 12h4',
			'M17 12h4',
			'm6 6 2.5 2.5',
			'm15.5 15.5 2.5 2.5',
			'm6 18 2.5-2.5',
			'm15.5 8.5 2.5-2.5'
		],
		alert: ['M12 3 2 20h20z', 'M12 10v4', 'M12 17h.01'],
		chevron: ['m9 6 6 6-6 6'],
		grid: ['M4 4h7v7H4z', 'M13 4h7v7h-7z', 'M4 13h7v7H4z', 'M13 13h7v7h-7z']
	} as const;

	export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
	interface Props {
		name: IconName;
		/** Size in px. */
		size?: number;
	}

	let { name, size = 16 }: Props = $props();
</script>

<svg
	class="icon"
	width={size}
	height={size}
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width="2"
	stroke-linecap="round"
	stroke-linejoin="round"
	aria-hidden="true"
	focusable="false"
>
	{#each PATHS[name] as d (d)}
		<path {d} />
	{/each}
</svg>

<style>
	.icon {
		flex: none;
	}
</style>
