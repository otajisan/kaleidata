import type { ChartKind } from '../spec';

/**
 * Which of the six logo colours (--kaleido-1 to 6 in theme.css) marks each
 * kind of chart in the gallery. Only a label: the chart keeps its theme.
 */
export const KIND_TONES: Record<ChartKind, number> = {
	table: 6,
	bar: 1,
	line: 2,
	scatter: 5,
	pie: 3,
	heatmap: 4,
	histogram: 6,
	boxplot: 2,
	treemap: 3
};
