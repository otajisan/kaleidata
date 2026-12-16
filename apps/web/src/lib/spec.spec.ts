import { describe, expect, it } from 'vitest';
import { isValidSpec, SPEC_VERSION, type ChartSpec } from './spec';

const bar = (): ChartSpec => ({
	spec_version: SPEC_VERSION,
	kind: 'bar',
	encodings: [
		{ channel: 'x', field: 0, measure: 'nominal' },
		{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'count' }
	],
	data: {
		fields: ['k', 'count'],
		columns: [
			['a', 'b'],
			[1, null]
		]
	}
});

/** A spec whose parts may be set to anything, to build broken specs. */
interface Loose {
	spec_version: unknown;
	kind: unknown;
	encodings: Partial<
		Record<'channel' | 'field' | 'measure' | 'aggregate' | 'time_unit' | 'stack', unknown>
	>[];
	data: { fields: unknown[]; columns: unknown[][] };
}

/** Applies `change` to a fresh, valid spec and returns it as untyped data. */
const broken = (change: (spec: Loose) => void): unknown => {
	const spec: Loose = structuredClone(bar());
	change(spec);
	return spec;
};

describe('isValidSpec', () => {
	it('accepts a valid spec', () => {
		expect(isValidSpec(bar())).toBe(true);
	});

	it('accepts a stacked value encoding', () => {
		const spec = bar();
		spec.encodings[1] = { ...spec.encodings[1], stack: true };
		expect(isValidSpec(spec)).toBe(true);
	});

	it('accepts a time unit on an encoding', () => {
		const spec = bar();
		spec.encodings[0] = { ...spec.encodings[0], time_unit: 'month' };
		expect(isValidSpec(spec)).toBe(true);
	});

	it('accepts a histogram with bin starts, ends and counts', () => {
		expect(
			isValidSpec({
				spec_version: SPEC_VERSION,
				kind: 'histogram',
				encodings: [
					{ channel: 'x', field: 0, measure: 'quantitative' },
					{ channel: 'x2', field: 1, measure: 'quantitative' },
					{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'count' }
				],
				data: { fields: ['n', 'n', 'count'], columns: [[0], [1], [4]] }
			})
		).toBe(true);
	});

	it('rejects a histogram without bin ends', () => {
		expect(
			isValidSpec({
				spec_version: SPEC_VERSION,
				kind: 'histogram',
				encodings: [
					{ channel: 'x', field: 0, measure: 'quantitative' },
					{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'count' }
				],
				data: { fields: ['n', 'count'], columns: [[0], [4]] }
			})
		).toBe(false);
	});

	it('accepts a box plot only with every statistic', () => {
		const statistics = ['lower_whisker', 'q1', 'median', 'q3', 'upper_whisker', 'outlier'] as const;
		const box = (count: number) => ({
			spec_version: SPEC_VERSION,
			kind: 'boxplot',
			encodings: [
				{ channel: 'x', field: 0, measure: 'nominal' },
				...statistics.slice(0, count).map((aggregate, i) => ({
					channel: 'y',
					field: i + 1,
					measure: 'quantitative',
					aggregate
				}))
			],
			data: {
				fields: Array.from({ length: 7 }, () => 'n'),
				columns: [['a'], [1], [2], [3], [4], [5], [null]]
			}
		});
		expect(isValidSpec(box(6))).toBe(true);
		expect(isValidSpec(box(5))).toBe(false);
	});

	it('accepts a table with no encodings and no rows', () => {
		expect(
			isValidSpec({
				spec_version: SPEC_VERSION,
				kind: 'table',
				encodings: [],
				data: { fields: ['a'], columns: [[]] }
			})
		).toBe(true);
	});

	it.each([
		['another version', (s: Loose) => (s.spec_version = 2)],
		['an unknown kind', (s: Loose) => (s.kind = 'radar')],
		['an encoding beyond the fields', (s: Loose) => (s.encodings[1].field = 2)],
		['a fractional field index', (s: Loose) => (s.encodings[1].field = 0.5)],
		['an unknown channel', (s: Loose) => (s.encodings[0].channel = 'z')],
		['an unknown aggregate', (s: Loose) => (s.encodings[1].aggregate = 'p99')],
		['an unknown time unit', (s: Loose) => (s.encodings[0].time_unit = 'decade')],
		['a stack that is not a boolean', (s: Loose) => (s.encodings[1].stack = 'yes')],
		['fewer columns than fields', (s: Loose) => s.data.columns.pop()],
		['columns of different lengths', (s: Loose) => s.data.columns[1].push(3)],
		['a non-finite number', (s: Loose) => (s.data.columns[1][0] = Infinity)],
		['an object as a value', (s: Loose) => (s.data.columns[0][0] = {})],
		['a non-text field name', (s: Loose) => (s.data.fields[0] = 1)],
		['a missing channel the kind needs', (s: Loose) => s.encodings.pop()]
	])('rejects %s', (_, change) => {
		expect(isValidSpec(broken(change))).toBe(false);
	});

	it('rejects values that are not specs', () => {
		expect(isValidSpec(null)).toBe(false);
		expect(isValidSpec([])).toBe(false);
		expect(isValidSpec('bar')).toBe(false);
	});
});
