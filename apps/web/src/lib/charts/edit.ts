/**
 * Editing one chart (ADR-0021): its look, which is laid over the ECharts
 * option and never enters the ChartSpec, and what can be chosen for its data,
 * which the core rebuilds (ADR-0020).
 */

import type { Aggregate, Binding, Channel, ChartKind, MeasureType, Schema } from '../spec';
import type { ChartOption } from './adapter';
import type { ChartTheme } from './themes';

/** What a person changed about the look of a chart. Plain text throughout. */
export interface Look {
	/** Empty for the automatic title. */
	title: string;
	/** Empty for the automatic axis names. */
	xName: string;
	yName: string;
	/** False to hide the legend (only charts with series have one). */
	legend: boolean;
	/** Which colour of the palette comes first. */
	color: number;
}

export const DEFAULT_LOOK: Look = { title: '', xName: '', yName: '', legend: true, color: 0 };

/** The theme with its palette starting at the `color`-th colour. */
export function withFirstColor(theme: ChartTheme, color: number): ChartTheme {
	const start = color % theme.palette.length;
	if (start === 0) return theme;
	return { ...theme, palette: [...theme.palette.slice(start), ...theme.palette.slice(0, start)] };
}

/** Space a title takes above the chart, in pixels. */
const TITLE_HEIGHT = 36;

/** Distance from the top without a legend. */
const PLAIN_TOP = 32;

const below = (top: unknown, by: number) => (typeof top === 'number' ? top : 0) + by;

/**
 * Lays `look` over an option of `toOption`. The title is drawn only with
 * `drawTitle` (in files; a card shows it as a heading) and if it was set.
 */
export function applyLook(option: ChartOption, look: Look, drawTitle = false): ChartOption {
	const out: ChartOption = { ...option };
	if (look.xName && out.xAxis && !Array.isArray(out.xAxis)) {
		out.xAxis = { ...out.xAxis, name: look.xName };
	}
	if (look.yName && out.yAxis && !Array.isArray(out.yAxis)) {
		out.yAxis = { ...out.yAxis, name: look.yName };
	}
	const grid = out.grid && !Array.isArray(out.grid) ? out.grid : null;
	const legend = out.legend && !Array.isArray(out.legend) ? out.legend : null;
	if (!look.legend && legend) {
		delete out.legend;
		if (grid) out.grid = { ...grid, top: PLAIN_TOP };
	}
	const title = look.title.trim();
	if (!drawTitle || !title) return out;

	out.title = {
		text: title,
		left: 'center',
		top: 8,
		textStyle: { fontSize: 18, width: 900, overflow: 'truncate' }
	};
	if (out.grid && !Array.isArray(out.grid)) {
		out.grid = { ...out.grid, top: below(out.grid.top, TITLE_HEIGHT) };
	}
	if (out.legend && !Array.isArray(out.legend)) {
		out.legend = { ...out.legend, top: below(out.legend.top, TITLE_HEIGHT) };
	}
	if (Array.isArray(out.series)) {
		out.series = out.series.map((series) =>
			series.type === 'pie' || series.type === 'treemap'
				? { ...series, top: below(series.top, TITLE_HEIGHT) }
				: series
		);
	}
	return out;
}

/** One choice of a column in the editor. */
export interface ColumnField {
	channel: Channel;
	label: string;
	measures: readonly MeasureType[];
	/** What leaving the channel unbound means; absent if it must be bound. */
	none?: string;
}

const CATEGORY = ['nominal', 'ordinal'] as const;
const QUANTITY = ['quantitative'] as const;
const TIME = ['temporal'] as const;
const ROWS = '行の件数';
const NO_SPLIT = '分けない';

/**
 * The columns each kind uses. This only narrows the choices on the page: the
 * core decides whether the chart can be drawn (`Conditions` of each rule).
 */
export const COLUMN_FIELDS: Record<ChartKind, readonly ColumnField[]> = {
	table: [],
	bar: [
		{ channel: 'x', label: '分類', measures: CATEGORY },
		{ channel: 'y', label: '値', measures: QUANTITY, none: ROWS },
		{ channel: 'color', label: '系列', measures: CATEGORY, none: NO_SPLIT }
	],
	line: [
		{ channel: 'x', label: '日時', measures: TIME },
		{ channel: 'y', label: '値', measures: QUANTITY, none: ROWS },
		{ channel: 'color', label: '系列', measures: CATEGORY, none: NO_SPLIT }
	],
	scatter: [
		{ channel: 'x', label: '横軸', measures: QUANTITY },
		{ channel: 'y', label: '縦軸', measures: QUANTITY },
		{ channel: 'size', label: '大きさ', measures: QUANTITY, none: '同じ大きさ' }
	],
	pie: [
		{ channel: 'color', label: '分類', measures: CATEGORY },
		{ channel: 'theta', label: '値', measures: QUANTITY, none: ROWS }
	],
	heatmap: [
		{ channel: 'x', label: '横軸', measures: CATEGORY },
		{ channel: 'y', label: '縦軸', measures: CATEGORY }
	],
	histogram: [{ channel: 'x', label: '値', measures: QUANTITY }],
	boxplot: [
		{ channel: 'x', label: '分類', measures: CATEGORY },
		{ channel: 'y', label: '値', measures: QUANTITY }
	],
	treemap: [
		{ channel: 'color', label: '分類', measures: CATEGORY },
		{ channel: 'detail', label: '内訳', measures: CATEGORY, none: NO_SPLIT },
		{ channel: 'size', label: '値', measures: QUANTITY, none: ROWS }
	]
};

/** The channel whose values are aggregated, and how they can be. */
const AGGREGATION: Partial<Record<ChartKind, { channel: Channel; choices: readonly Aggregate[] }>> =
	{
		bar: { channel: 'y', choices: ['sum', 'mean', 'min', 'max'] },
		line: { channel: 'y', choices: ['sum', 'mean', 'min', 'max'] },
		// Parts of a whole must add up.
		pie: { channel: 'theta', choices: ['sum'] },
		treemap: { channel: 'size', choices: ['sum'] }
	};

/** The aggregates to choose from; none if the chart shows counts or single rows. */
export function aggregateChoices(kind: ChartKind, binding: Binding): readonly Aggregate[] {
	const aggregation = AGGREGATION[kind];
	if (!aggregation || binding.channels[aggregation.channel] === undefined) return [];
	return aggregation.choices;
}

/** Columns that can be bound to `field`, with their index in the schema. */
export function columnChoices(
	field: ColumnField,
	schema: Schema
): { index: number; name: string }[] {
	return schema.columns.flatMap(({ name, measure }, index) =>
		field.measures.includes(measure) ? [{ index, name }] : []
	);
}

/** `binding` with `channel` bound to `column`, or unbound without one. */
export function bindColumn(
	kind: ChartKind,
	binding: Binding,
	channel: Channel,
	column: number | undefined
): Binding {
	const channels = { ...binding.channels };
	if (column === undefined) delete channels[channel];
	else channels[channel] = column;
	// An aggregate was chosen for the column that was there; a row count takes none.
	const keeps = AGGREGATION[kind]?.channel !== channel;
	return keeps && binding.aggregate ? { channels, aggregate: binding.aggregate } : { channels };
}

/** `binding` with a chosen aggregate, or the automatic one without. */
export function chooseAggregate(binding: Binding, aggregate: Aggregate | undefined): Binding {
	return aggregate ? { channels: binding.channels, aggregate } : { channels: binding.channels };
}
