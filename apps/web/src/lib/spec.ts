/**
 * Types of the data that the core returns (ChartSpec and friends, ADR-0004),
 * and the UI-side check of every ChartSpec before it is drawn.
 *
 * Column names and values are user data: render them as text, never as HTML,
 * and never log them (ADR-0001).
 */

/** Version of the ChartSpec format this UI understands. */
export const SPEC_VERSION = 1;

export const CHART_KINDS = [
	'table',
	'bar',
	'line',
	'scatter',
	'pie',
	'heatmap',
	'histogram',
	'boxplot',
	'treemap'
] as const;
export const CHANNELS = ['x', 'x2', 'y', 'color', 'size', 'theta', 'detail'] as const;
export const MEASURES = ['quantitative', 'temporal', 'ordinal', 'nominal'] as const;
export const AGGREGATES = [
	'count',
	'sum',
	'mean',
	'min',
	'max',
	'q1',
	'median',
	'q3',
	'lower_whisker',
	'upper_whisker',
	'outlier'
] as const;
export const TIME_UNITS = ['minute', 'hour', 'day', 'week', 'month', 'year'] as const;
export const DATA_TYPES = ['integer', 'float', 'boolean', 'date', 'date_time', 'string'] as const;

export type ChartKind = (typeof CHART_KINDS)[number];
export type Channel = (typeof CHANNELS)[number];
export type MeasureType = (typeof MEASURES)[number];
export type Aggregate = (typeof AGGREGATES)[number];
export type TimeUnit = (typeof TIME_UNITS)[number];
export type DataType = (typeof DATA_TYPES)[number];

/** A cell: missing, a finite number, a boolean, or text (dates are ISO 8601 text). */
export type Value = null | number | boolean | string;

export interface Encoding {
	channel: Channel;
	/** Index into `data.fields`. */
	field: number;
	measure: MeasureType;
	aggregate?: Aggregate;
	/** Time step the core grouped the values by; each value is the start of a step (ADR-0009). */
	time_unit?: TimeUnit;
	/** True if the series (split by `color`) are stacked, not side by side (ADR-0013). */
	stack?: boolean;
}

export interface ChartSpec {
	spec_version: number;
	kind: ChartKind;
	encodings: Encoding[];
	data: {
		/** Field names (labels only). */
		fields: string[];
		/** One array per field, all of the same length. */
		columns: Value[][];
	};
}

export interface ColumnProfile {
	name: string;
	data_type: DataType;
	measure: MeasureType;
	cardinality: number;
	missing_ratio: number;
}

export interface Schema {
	row_count: number;
	columns: ColumnProfile[];
}

/** The columns a chart is built from (ADR-0020). */
export interface Binding {
	/** Column index for each channel. */
	channels: Partial<Record<Channel, number>>;
	/** How to aggregate the values; the core decides if it is absent. */
	aggregate?: Aggregate;
}

/** Why the core cannot draw a chart. Holds column indexes and numbers only. */
export type Reason = { reason: string } & Record<string, unknown>;

/** A candidate that was not drawn, and why. */
export interface Rejected {
	kind: ChartKind;
	binding: Binding;
	reason: Reason;
}

/** Candidates of a kind that were left out by the cap and never tried (ADR-0016). */
export interface Omitted {
	kind: ChartKind;
	count: number;
	/** True if counting stopped at its limit, so there may be more than `count`. */
	at_least: boolean;
}

export type InputFormat =
	| { type: 'json' }
	| { type: 'ndjson' }
	| { type: 'delimited'; delimiter: 'comma' | 'tab' | 'semicolon' | 'pipe'; has_header: boolean };

export interface Analysis {
	format: InputFormat;
	schema: Schema;
	specs: ChartSpec[];
	/** What each spec was built from, in the order of `specs`. */
	bindings: Binding[];
	rejected: Rejected[];
	omitted: Omitted[];
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isOneOf<T extends string>(values: readonly T[], value: unknown): value is T {
	return typeof value === 'string' && (values as readonly string[]).includes(value);
}

function isValue(value: unknown): value is Value {
	return (
		value === null ||
		typeof value === 'boolean' ||
		typeof value === 'string' ||
		(typeof value === 'number' && Number.isFinite(value))
	);
}

function isEncoding(value: unknown, fieldCount: number): value is Encoding {
	return (
		isRecord(value) &&
		isOneOf(CHANNELS, value.channel) &&
		Number.isInteger(value.field) &&
		(value.field as number) >= 0 &&
		(value.field as number) < fieldCount &&
		isOneOf(MEASURES, value.measure) &&
		(value.aggregate === undefined || isOneOf(AGGREGATES, value.aggregate)) &&
		(value.time_unit === undefined || isOneOf(TIME_UNITS, value.time_unit)) &&
		(value.stack === undefined || typeof value.stack === 'boolean')
	);
}

/** Channels each kind needs; the adapter relies on them. */
const REQUIRED_CHANNELS: Record<ChartKind, readonly Channel[]> = {
	table: [],
	bar: ['x', 'y'],
	line: ['x', 'y'],
	scatter: ['x', 'y'],
	pie: ['color', 'theta'],
	heatmap: ['x', 'y', 'color'],
	// Bins: start (x), end (x2) and count (y) per row (ADR-0010).
	histogram: ['x', 'x2', 'y'],
	boxplot: ['x', 'y'],
	// Top-level categories (color) and their amounts (size); detail is optional (ADR-0015).
	treemap: ['color', 'size']
};

/** Statistics a box plot carries on its `y` fields (ADR-0011). */
export const BOXPLOT_STATISTICS = [
	'lower_whisker',
	'q1',
	'median',
	'q3',
	'upper_whisker',
	'outlier'
] as const satisfies readonly Aggregate[];

/** Checks a binding from the worker. */
export function isBinding(value: unknown): value is Binding {
	return (
		isRecord(value) &&
		isRecord(value.channels) &&
		Object.entries(value.channels).every(
			([channel, column]) => isOneOf(CHANNELS, channel) && Number.isInteger(column)
		) &&
		(value.aggregate === undefined || isOneOf(AGGREGATES, value.aggregate))
	);
}

/** Checks a reason from the worker. */
export function isReason(value: unknown): value is Reason {
	return isRecord(value) && typeof value.reason === 'string';
}

/** Checks an entry of the rejected list from the worker (index-only data). */
export function isRejected(value: unknown): value is Rejected {
	return (
		isRecord(value) &&
		isOneOf(CHART_KINDS, value.kind) &&
		isBinding(value.binding) &&
		isReason(value.reason)
	);
}

/** Checks an entry of the omitted counts from the worker (ADR-0016). */
export function isOmitted(value: unknown): value is Omitted {
	return (
		isRecord(value) &&
		isOneOf(CHART_KINDS, value.kind) &&
		Number.isSafeInteger(value.count) &&
		(value.count as number) >= 0 &&
		typeof value.at_least === 'boolean'
	);
}

/**
 * Checks that a value received from the worker is a ChartSpec this UI can
 * draw: the version, the kind, every encoding pointing at a field, every
 * column having one value per row (as `ChartSpec::validate` in the core), and
 * the channels the kind needs.
 */
export function isValidSpec(value: unknown): value is ChartSpec {
	if (!isRecord(value) || value.spec_version !== SPEC_VERSION) return false;
	if (!isOneOf(CHART_KINDS, value.kind) || !isRecord(value.data)) return false;
	const { fields, columns } = value.data;
	if (!Array.isArray(fields) || !fields.every((f) => typeof f === 'string')) return false;
	if (!Array.isArray(columns) || columns.length !== fields.length) return false;
	const rows = Array.isArray(columns[0]) ? columns[0].length : 0;
	for (const column of columns) {
		if (!Array.isArray(column) || column.length !== rows || !column.every(isValue)) return false;
	}
	if (
		!Array.isArray(value.encodings) ||
		!value.encodings.every((e: unknown) => isEncoding(e, fields.length))
	) {
		return false;
	}
	const channels = new Set(value.encodings.map((e) => e.channel));
	if (value.kind === 'boxplot') {
		const statistics = new Set(
			value.encodings.filter((e) => e.channel === 'y').map((e) => e.aggregate)
		);
		if (!BOXPLOT_STATISTICS.every((s) => statistics.has(s))) return false;
	}
	return REQUIRED_CHANNELS[value.kind].every((c) => channels.has(c));
}
