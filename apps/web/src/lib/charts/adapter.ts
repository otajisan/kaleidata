/**
 * Adapter from ChartSpec (ADR-0004) to ECharts options (ADR-0003).
 *
 * Pure functions: they take a validated spec and return an option object, so
 * they are tested without a DOM. Column names and values are untrusted text:
 * they are passed to ECharts only as data and plain labels, never inside a
 * formatter template or HTML, and tooltips use rich text (drawn on the
 * canvas), not HTML.
 */

import type {
	BarSeriesOption,
	BoxplotSeriesOption,
	HeatmapSeriesOption,
	LineSeriesOption,
	PieSeriesOption,
	ScatterSeriesOption,
	TreemapSeriesOption
} from 'echarts/charts';
import type {
	GridComponentOption,
	LegendComponentOption,
	TitleComponentOption,
	TooltipComponentOption,
	VisualMapComponentOption
} from 'echarts/components';
import type { ComposeOption } from 'echarts/core';
import { BOXPLOT_STATISTICS } from '../spec';
import { THEMES, type ChartTheme } from './themes';
import type { Aggregate, Channel, ChartKind, ChartSpec, TimeUnit, Value } from '../spec';

/** ECharts option made only of the parts registered in `echarts.ts`. */
export type ChartOption = ComposeOption<
	| BarSeriesOption
	| BoxplotSeriesOption
	| LineSeriesOption
	| ScatterSeriesOption
	| PieSeriesOption
	| HeatmapSeriesOption
	| TreemapSeriesOption
	| GridComponentOption
	| LegendComponentOption
	| TitleComponentOption
	| TooltipComponentOption
	| VisualMapComponentOption
>;

export const KIND_LABELS: Record<ChartKind, string> = {
	table: 'テーブル',
	bar: '棒グラフ',
	line: '折れ線グラフ',
	scatter: '散布図',
	pie: '円グラフ',
	heatmap: 'ヒートマップ',
	histogram: 'ヒストグラム',
	boxplot: '箱ひげ図',
	treemap: 'ツリーマップ'
};

export const AGGREGATE_LABELS: Record<Aggregate, string> = {
	count: '件数',
	sum: '合計',
	mean: '平均',
	min: '最小',
	max: '最大',
	q1: '第 1 四分位',
	median: '中央値',
	q3: '第 3 四分位',
	lower_whisker: 'ひげの下端',
	upper_whisker: 'ひげの上端',
	outlier: '外れ値'
};

const TIME_UNIT_LABELS: Record<TimeUnit, string> = {
	minute: '分ごと',
	hour: '時間ごと',
	day: '日ごと',
	week: '週ごと',
	month: '月ごと',
	year: '年ごと'
};

/** Label shown for a missing value. */
export const MISSING_LABEL = '（欠損）';

/** Turns a cell into a category label. */
export function label(value: Value): string {
	if (value === null) return MISSING_LABEL;
	return String(value);
}

/** Turns a cell into a number for a value axis; anything else is a gap. */
function numeric(value: Value): number | null {
	return typeof value === 'number' ? value : null;
}

function field(spec: ChartSpec, channel: Channel): number {
	const encoding = spec.encodings.find((e) => e.channel === channel);
	if (!encoding) throw new Error(`The spec has no ${channel} encoding.`);
	return encoding.field;
}

function column(spec: ChartSpec, channel: Channel): Value[] {
	return spec.data.columns[field(spec, channel)] ?? [];
}

function fieldName(spec: ChartSpec, channel: Channel): string {
	return spec.data.fields[field(spec, channel)] ?? '';
}

/**
 * Axis or value name with the aggregate or time step, for example
 * "units（合計）" or "date（月ごと）".
 */
function measureName(spec: ChartSpec, channel: Channel): string {
	const encoding = spec.encodings.find((e) => e.channel === channel);
	const name = fieldName(spec, channel);
	if (encoding?.time_unit) return `${name}（${TIME_UNIT_LABELS[encoding.time_unit]}）`;
	if (!encoding?.aggregate) return name;
	if (encoding.aggregate === 'count') return AGGREGATE_LABELS.count;
	return `${name}（${AGGREGATE_LABELS[encoding.aggregate]}）`;
}

/** Title of a card, for example "棒グラフ: product × units（合計）". Plain text. */
export function describe(spec: ChartSpec): string {
	const kind = KIND_LABELS[spec.kind];
	switch (spec.kind) {
		case 'table':
			return `${kind}（${spec.data.fields.length} 列）`;
		case 'pie':
			return `${kind}: ${fieldName(spec, 'color')} × ${measureName(spec, 'theta')}`;
		case 'heatmap':
			return `${kind}: ${fieldName(spec, 'x')} × ${fieldName(spec, 'y')}（件数）`;
		case 'treemap': {
			const nested = hasChannel(spec, 'detail') ? ` > ${fieldName(spec, 'detail')}` : '';
			return `${kind}: ${fieldName(spec, 'color')}${nested} × ${measureName(spec, 'size')}`;
		}
		case 'histogram':
			return `${kind}: ${fieldName(spec, 'x')}（件数）`;
		case 'boxplot':
			return `${kind}: ${fieldName(spec, 'x')} × ${statisticName(spec)}`;
		case 'scatter': {
			const title = `${kind}: ${fieldName(spec, 'x')} × ${fieldName(spec, 'y')}`;
			const sized = spec.encodings.some((e) => e.channel === 'size');
			return sized ? `${title}、大きさ: ${fieldName(spec, 'size')}` : title;
		}
		default: {
			const title = `${kind}: ${measureName(spec, 'x')} × ${measureName(spec, 'y')}`;
			return hasSeries(spec) ? `${title}、${fieldName(spec, 'color')}ごと` : title;
		}
	}
}

// Shared parts. Rich-text tooltips are drawn on the canvas, so no HTML is built.
const tooltip = (trigger: 'item' | 'axis'): TooltipComponentOption => ({
	trigger,
	renderMode: 'richText',
	confine: true
});
// The plot shrinks so that axis labels and names both stay inside; with
// `containLabel` a name at the end of an axis is cut off.
const grid: GridComponentOption = {
	outerBoundsMode: 'same',
	outerBoundsContain: 'all',
	left: 8,
	right: 16,
	top: 32,
	bottom: 8
};
const base = { animation: false, grid };

function hasChannel(spec: ChartSpec, channel: Channel): boolean {
	return spec.encodings.some((e) => e.channel === channel);
}

/** True if the `color` channel splits the chart into series (ADR-0013). */
function hasSeries(spec: ChartSpec): boolean {
	return hasChannel(spec, 'color');
}

/** Rows grouped by series, in the core's order of the series keys. */
function seriesRows(spec: ChartSpec): { name: string; rows: number[] }[] {
	const colors = column(spec, 'color');
	const { names, index } = categories(colors);
	const series = names.map((name) => ({ name, rows: [] as number[] }));
	colors.forEach((color, row) => series[index.get(label(color)) ?? 0]?.rows.push(row));
	return series;
}

// Series need a legend; it sits above the plot. It stays on one line, with
// arrows for the rest, so that it never covers the plot of a narrow card.
// Tooltips show a name that is cut here in full.
const legend: LegendComponentOption = {
	type: 'scroll',
	top: 0,
	textStyle: { width: 200, overflow: 'truncate' }
};
const seriesGrid: GridComponentOption = { ...grid, top: 56 };

/** Stripes for shapes whose colour is already taken (ADR-0019). */
const STRIPES = {
	symbol: 'rect',
	color: 'rgba(255, 255, 255, 0.55)',
	dashArrayX: [1, 0],
	dashArrayY: [2, 5],
	rotation: -Math.PI / 4
};

/** True if the colour of the `i`-th series or slice repeats an earlier one. */
const repeats = (i: number, theme: ChartTheme) => i >= theme.palette.length;

/** Bars per category and series: stacked when the core says they add up. */
function seriesBar(spec: ChartSpec, theme: ChartTheme): ChartOption {
	const xs = column(spec, 'x');
	const ys = column(spec, 'y');
	const x = categories(xs);
	const stack = spec.encodings.find((e) => e.channel === 'y')?.stack === true;
	return {
		animation: false,
		grid: seriesGrid,
		legend,
		tooltip: tooltip('axis'),
		xAxis: { type: 'category', name: fieldName(spec, 'x'), data: x.names },
		yAxis: { type: 'value', name: measureName(spec, 'y') },
		series: seriesRows(spec).map(({ name, rows }, i) => {
			const data: (number | null)[] = x.names.map(() => null);
			for (const row of rows) {
				const at = x.index.get(label(xs[row] ?? null));
				if (at !== undefined) data[at] = numeric(ys[row] ?? null);
			}
			return {
				type: 'bar',
				name,
				data,
				...(stack ? { stack: 'total' } : {}),
				...(repeats(i, theme) ? { itemStyle: { decal: STRIPES } } : {})
			};
		})
	};
}

/** One line per series over time. */
function seriesLine(spec: ChartSpec, theme: ChartTheme): ChartOption {
	const xs = column(spec, 'x');
	const ys = column(spec, 'y');
	return {
		animation: false,
		grid: seriesGrid,
		legend,
		tooltip: tooltip('axis'),
		xAxis: { type: 'time', name: measureName(spec, 'x') },
		yAxis: { type: 'value', name: measureName(spec, 'y'), scale: true },
		series: seriesRows(spec).map(({ name, rows }, i) => ({
			type: 'line',
			name,
			data: rows.map((row) => [label(xs[row] ?? null), numeric(ys[row] ?? null)]),
			showSymbol: rows.length <= 100,
			...(repeats(i, theme) ? { lineStyle: { type: 'dashed' as const } } : {})
		}))
	};
}

function bar(spec: ChartSpec, theme: ChartTheme): ChartOption {
	if (hasSeries(spec)) return seriesBar(spec, theme);
	return {
		...base,
		tooltip: tooltip('axis'),
		xAxis: {
			type: 'category',
			name: fieldName(spec, 'x'),
			data: column(spec, 'x').map(label)
		},
		yAxis: { type: 'value', name: measureName(spec, 'y') },
		series: [{ type: 'bar', name: measureName(spec, 'y'), data: column(spec, 'y').map(numeric) }]
	};
}

function line(spec: ChartSpec, theme: ChartTheme): ChartOption {
	if (hasSeries(spec)) return seriesLine(spec, theme);
	const ys = column(spec, 'y');
	// Dates arrive as ISO 8601 text, which a time axis understands.
	const data = column(spec, 'x').map((x, i) => [label(x), numeric(ys[i] ?? null)]);
	return {
		...base,
		tooltip: tooltip('axis'),
		xAxis: { type: 'time', name: measureName(spec, 'x') },
		yAxis: { type: 'value', name: measureName(spec, 'y'), scale: true },
		series: [{ type: 'line', name: measureName(spec, 'y'), data, showSymbol: data.length <= 100 }]
	};
}

/** Smallest and largest bubble diameters, in pixels. */
export const BUBBLE_DIAMETERS = [6, 48] as const;

/**
 * Diameter of a bubble for `size` when the largest size is `max` (ADR-0014):
 * the area above the smallest bubble grows in proportion to the size, so the
 * diameter grows with its square root. Zero (and a missing or negative size,
 * which the core never sends) gets the smallest bubble, so it stays visible.
 */
export function bubbleDiameter(size: number | null, max: number): number {
	const [min, largest] = BUBBLE_DIAMETERS;
	if (size === null || !(size > 0) || !(max > 0)) return min;
	return min + (largest - min) * Math.sqrt(Math.min(size / max, 1));
}

/** A scatter plot whose points are sized by the `size` field. */
function bubble(spec: ChartSpec): ChartOption {
	const xs = column(spec, 'x');
	const ys = column(spec, 'y');
	const sizes = column(spec, 'size').map(numeric);
	const max = sizes.reduce<number>((m, s) => (s !== null && s > m ? s : m), 0);
	const data = xs.map((x, i) => {
		const size = sizes[i] ?? null;
		return {
			value: [numeric(x), numeric(ys[i] ?? null), size],
			symbolSize: bubbleDiameter(size, max)
		};
	});
	return {
		...base,
		tooltip: tooltip('item'),
		xAxis: { type: 'value', name: fieldName(spec, 'x'), scale: true },
		yAxis: { type: 'value', name: fieldName(spec, 'y'), scale: true },
		series: [{ type: 'scatter', name: fieldName(spec, 'size'), data, itemStyle: { opacity: 0.6 } }]
	};
}

/** A scatter plot with more points than this gets small, simple points. */
const MANY_POINTS = 1000;

function scatter(spec: ChartSpec): ChartOption {
	if (spec.encodings.some((e) => e.channel === 'size')) return bubble(spec);
	const ys = column(spec, 'y');
	const data = column(spec, 'x').map((x, i) => [numeric(x), numeric(ys[i] ?? null)]);
	const many = data.length > MANY_POINTS;
	return {
		...base,
		tooltip: tooltip('item'),
		xAxis: { type: 'value', name: fieldName(spec, 'x'), scale: true },
		yAxis: { type: 'value', name: fieldName(spec, 'y'), scale: true },
		// Many points are drawn as one element: with one for each, a single
		// chart blocks the UI for too long (ADR-0023).
		series: [
			{
				type: 'scatter',
				data,
				symbolSize: many ? 3 : 6,
				large: many,
				largeThreshold: MANY_POINTS
			}
		]
	};
}

function pie(spec: ChartSpec, theme: ChartTheme): ChartOption {
	const values = column(spec, 'theta');
	return {
		animation: false,
		tooltip: tooltip('item'),
		series: [
			{
				type: 'pie',
				name: measureName(spec, 'theta'),
				radius: '65%',
				data: column(spec, 'color').map((name, i) => ({
					name: label(name),
					value: numeric(values[i] ?? null) ?? 0,
					...(repeats(i, theme) ? { itemStyle: { decal: STRIPES } } : {})
				}))
			}
		]
	};
}

interface TreemapNode {
	name: string;
	value: number;
	children?: TreemapNode[];
}

/**
 * Rectangles per category, and per `detail` within each category when the
 * spec has one (ADR-0015). Rows of a nested treemap come sorted by category,
 * so the children of a category are its consecutive rows.
 */
export function treemapNodes(spec: ChartSpec): TreemapNode[] {
	const names = column(spec, 'color');
	const values = column(spec, 'size');
	const node = (name: Value, i: number): TreemapNode => ({
		name: label(name),
		value: numeric(values[i] ?? null) ?? 0
	});
	if (!hasChannel(spec, 'detail')) return names.map(node);
	const details = column(spec, 'detail');
	const parents = new Map<string, TreemapNode & { children: TreemapNode[] }>();
	names.forEach((name, i) => {
		const key = label(name);
		let parent = parents.get(key);
		if (!parent) {
			parent = { name: key, value: 0, children: [] };
			parents.set(key, parent);
		}
		const child = node(details[i] ?? null, i);
		parent.children.push(child);
		parent.value += child.value;
	});
	return [...parents.values()];
}

function treemap(spec: ChartSpec, theme: ChartTheme): ChartOption {
	const nested = hasChannel(spec, 'detail');
	return {
		animation: false,
		tooltip: tooltip('item'),
		series: [
			{
				type: 'treemap',
				name: measureName(spec, 'size'),
				data: treemapNodes(spec),
				// A card is too small to zoom into; show everything at once.
				roam: false,
				nodeClick: false,
				breadcrumb: { show: false },
				itemStyle: { borderColor: theme.surface },
				top: 8,
				right: 8,
				bottom: 8,
				left: 8,
				// Level 0 is the root; level 1 holds the categories. With details,
				// each category shows its name in a header above its children.
				levels: nested
					? [
							{ itemStyle: { gapWidth: 2 } },
							{
								itemStyle: { borderColor: theme.surface, borderWidth: 2, gapWidth: 1 },
								upperLabel: { show: true, height: 18 }
							},
							{ itemStyle: { borderColor: theme.surface, borderWidth: 1 } }
						]
					: [{ itemStyle: { gapWidth: 1 } }]
			}
		]
	};
}

/** Compares text by code point, as Rust orders `str`. */
function compareText(a: string, b: string): number {
	const x = [...a];
	const y = [...b];
	for (let i = 0; i < Math.min(x.length, y.length); i++) {
		const d = (x[i]?.codePointAt(0) ?? 0) - (y[i]?.codePointAt(0) ?? 0);
		if (d !== 0) return d;
	}
	return x.length - y.length;
}

const TYPE_ORDER = { boolean: 0, number: 1, string: 2 } as const;

/**
 * Orders cells as the core orders group keys: false before true, numbers by
 * value, text (including ISO dates) by code point; missing values last.
 */
export function compareValues(a: Value, b: Value): number {
	if (a === null || b === null) return (a === null ? 1 : 0) - (b === null ? 1 : 0);
	const ta = TYPE_ORDER[typeof a as keyof typeof TYPE_ORDER];
	const tb = TYPE_ORDER[typeof b as keyof typeof TYPE_ORDER];
	if (ta !== tb) return ta - tb;
	if (typeof a === 'string' && typeof b === 'string') return compareText(a, b);
	return Number(a) - Number(b);
}

/** Distinct values in the core's order, as labels, and the index of each label. */
function categories(values: Value[]): { names: string[]; index: Map<string, number> } {
	const distinct = new Map<string, Value>();
	for (const value of values) {
		const name = label(value);
		if (!distinct.has(name)) distinct.set(name, value);
	}
	const sorted = [...distinct.entries()].sort(([, a], [, b]) => compareValues(a, b));
	const names = sorted.map(([name]) => name);
	return { names, index: new Map(names.map((name, i) => [name, i])) };
}

function heatmap(spec: ChartSpec, theme: ChartTheme): ChartOption {
	const xs = column(spec, 'x');
	const ys = column(spec, 'y');
	const counts = column(spec, 'color');
	const x = categories(xs);
	const y = categories(ys);
	const data = xs.map((value, i) => [
		x.index.get(label(value)) ?? 0,
		y.index.get(label(ys[i] ?? null)) ?? 0,
		numeric(counts[i] ?? null) ?? 0
	]);
	const max = data.reduce((m, d) => Math.max(m, d[2] ?? 0), 1);
	return {
		animation: false,
		grid: { ...grid, bottom: 48 },
		tooltip: tooltip('item'),
		xAxis: { type: 'category', name: fieldName(spec, 'x'), data: x.names },
		yAxis: { type: 'category', name: fieldName(spec, 'y'), data: y.names },
		visualMap: {
			min: 0,
			max,
			calculable: false,
			orient: 'horizontal',
			left: 'center',
			bottom: 0,
			itemHeight: 120,
			inRange: { color: [...theme.ramp] }
		},
		series: [{ type: 'heatmap', name: AGGREGATE_LABELS.count, data }]
	};
}

/** Label of a histogram bin, for example "0.2–0.4". */
export function binLabel(start: Value, end: Value): string {
	return `${label(start)}–${label(end)}`;
}

/**
 * Bars that touch, one per bin of equal width (ADR-0010). The bins are laid
 * out as categories in order, labelled with their range.
 */
function histogram(spec: ChartSpec, theme: ChartTheme): ChartOption {
	const ends = column(spec, 'x2');
	return {
		...base,
		tooltip: tooltip('axis'),
		xAxis: {
			type: 'category',
			name: fieldName(spec, 'x'),
			data: column(spec, 'x').map((start, i) => binLabel(start, ends[i] ?? null))
		},
		yAxis: { type: 'value', name: AGGREGATE_LABELS.count },
		series: [
			{
				type: 'bar',
				name: AGGREGATE_LABELS.count,
				data: column(spec, 'y').map(numeric),
				barCategoryGap: '0%',
				itemStyle: { borderColor: theme.surface, borderWidth: 1 }
			}
		]
	};
}

/** The `y` field that carries `statistic` (box plots, ADR-0011). */
function statistic(spec: ChartSpec, statistic: Aggregate): Value[] {
	const encoding = spec.encodings.find((e) => e.channel === 'y' && e.aggregate === statistic);
	return encoding ? (spec.data.columns[encoding.field] ?? []) : [];
}

/** Name of the column a box plot summarises. */
function statisticName(spec: ChartSpec): string {
	const encoding = spec.encodings.find((e) => e.channel === 'y' && e.aggregate === 'median');
	return encoding ? (spec.data.fields[encoding.field] ?? '') : '';
}

/**
 * One box per category and the outliers as points. Rows with a median are
 * boxes; rows with an outlier are points of the box with the same category.
 */
function boxplot(spec: ChartSpec): ChartOption {
	const keys = column(spec, 'x');
	const [lower, q1, median, q3, upper, outlier] = BOXPLOT_STATISTICS.map((s) => statistic(spec, s));
	const names: string[] = [];
	const boxes: number[][] = [];
	keys.forEach((key, i) => {
		const five = [lower, q1, median, q3, upper].map((c) => numeric(c?.[i] ?? null));
		// Outlier rows have no statistics; a box needs all five.
		if (five.some((v) => v === null)) return;
		names.push(label(key));
		boxes.push(five as number[]);
	});
	const index = new Map(names.map((name, i) => [name, i]));
	const points: [number, number][] = [];
	keys.forEach((key, i) => {
		const value = numeric(outlier?.[i] ?? null);
		const box = index.get(label(key));
		if (value !== null && box !== undefined) points.push([box, value]);
	});
	const name = statisticName(spec);
	return {
		...base,
		tooltip: tooltip('item'),
		xAxis: { type: 'category', name: fieldName(spec, 'x'), data: names },
		yAxis: { type: 'value', name, scale: true },
		series: [
			{ type: 'boxplot', name, data: boxes },
			{ type: 'scatter', name: AGGREGATE_LABELS.outlier, data: points, symbolSize: 5 }
		]
	};
}

/**
 * Builds the ECharts option for a validated spec, or `null` for a table
 * (tables are rendered as HTML tables, not by ECharts). Give `echarts.init`
 * the same theme, through `echartsTheme`.
 */
export function toOption(spec: ChartSpec, theme: ChartTheme = THEMES.light): ChartOption | null {
	switch (spec.kind) {
		case 'table':
			return null;
		case 'bar':
			return bar(spec, theme);
		case 'line':
			return line(spec, theme);
		case 'scatter':
			return scatter(spec);
		case 'pie':
			return pie(spec, theme);
		case 'heatmap':
			return heatmap(spec, theme);
		case 'histogram':
			return histogram(spec, theme);
		case 'boxplot':
			return boxplot(spec);
		case 'treemap':
			return treemap(spec, theme);
	}
}
