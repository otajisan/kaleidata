<!--
  The kaleidoscope of the logo: one wedge of shapes, mirrored and turned six
  times. Decorative. Colours come from CSS classes, never a style attribute,
  which the CSP would block in the prerendered page (ADR-0026).
-->
<script lang="ts" module>
	type Shape =
		| { type: 'polygon'; points: string; tone: number }
		| { type: 'circle'; cx: number; cy: number; r: number; tone: number };

	/** Shapes inside the wedge from 0 to 30 degrees, centred on the origin. */
	const OUTER: Shape[] = [
		{ type: 'polygon', points: '40,0 92,0 80,46', tone: 1 },
		{ type: 'polygon', points: '18,0 46,0 40,23', tone: 3 },
		{ type: 'circle', cx: 58, cy: 14, r: 11, tone: 2 },
		{ type: 'circle', cx: 30, cy: 10, r: 5, tone: 5 },
		{ type: 'polygon', points: '62,10 78,10 72,36', tone: 5 },
		{ type: 'circle', cx: 88, cy: 22, r: 6, tone: 4 },
		{ type: 'circle', cx: 14, cy: 4, r: 4, tone: 6 }
	];

	const INNER: Shape[] = [
		{ type: 'polygon', points: '8,0 40,0 30,17', tone: 4 },
		{ type: 'circle', cx: 26, cy: 8, r: 7, tone: 6 },
		{ type: 'polygon', points: '30,4 46,4 42,22', tone: 2 }
	];

	/** Each wedge and its mirror image, turned to six places. */
	const COPIES = Array.from({ length: 6 }, (_, i) => i * 60).flatMap((angle) => [
		`rotate(${angle})`,
		`rotate(${angle}) scale(1 -1)`
	]);
</script>

<script lang="ts">
	interface Props {
		/** Turns faster, while a file is read. */
		busy?: boolean;
		/** Turns at all; off for the small logo. */
		spin?: boolean;
	}

	let { busy = false, spin = true }: Props = $props();
</script>

{#snippet wedge(shapes: Shape[])}
	{#each shapes as shape, i (i)}
		{#if shape.type === 'polygon'}
			<polygon class="tone-{shape.tone}" points={shape.points} />
		{:else}
			<circle class="tone-{shape.tone}" cx={shape.cx} cy={shape.cy} r={shape.r} />
		{/if}
	{/each}
{/snippet}

<svg
	class="kaleidoscope"
	class:spin
	class:busy
	viewBox="-100 -100 200 200"
	aria-hidden="true"
	focusable="false"
>
	<circle class="disc" r="99" />
	<g class="boost">
		<g class="outer">
			{#each COPIES as transform (transform)}
				<g {transform}>{@render wedge(OUTER)}</g>
			{/each}
		</g>
		<g class="inner">
			{#each COPIES as transform (transform)}
				<g {transform}>{@render wedge(INNER)}</g>
			{/each}
		</g>
	</g>
	<circle class="hub" r="5" />
</svg>

<style>
	.kaleidoscope {
		display: block;
		width: 100%;
		height: 100%;
	}

	.disc {
		fill: var(--surface);
		stroke: var(--border);
		stroke-width: 1;
	}

	.hub {
		fill: var(--surface);
	}

	polygon,
	circle:not(.disc, .hub) {
		fill: var(--tone);
		fill-opacity: 0.6;
	}

	/* The viewBox is centred, so the origin is the middle of the picture. */
	.outer,
	.inner,
	.boost {
		transform-origin: 0 0;
	}

	.spin .outer {
		animation: turn 90s linear infinite;
	}

	.spin .inner {
		animation: turn 60s linear infinite reverse;
	}

	.spin.busy .boost {
		animation: turn 3s linear infinite;
	}

	@keyframes turn {
		to {
			transform: rotate(360deg);
		}
	}
</style>
