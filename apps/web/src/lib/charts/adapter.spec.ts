import { describe as group, expect, it } from 'vitest';
import { SPEC_VERSION, type ChartSpec, type Encoding, type Value } from '../spec';
import {
	binLabel,
	BUBBLE_DIAMETERS,
	bubbleDiameter,
	compareValues,
	describe,
	label,
	MISSING_LABEL,
	toOption,
	treemapNodes
} from './adapter';

const spec = (
	kind: ChartSpec['kind'],
	encodings: Encoding[],
	fields: string[],
	columns: Value[][]
): ChartSpec => ({ spec_version: SPEC_VERSION, kind, encodings, data: { fields, columns } });

// Field names that would be dangerous if interpreted as HTML or as a template.
const HOSTILE = '<img src=x onerror=alert(1)> {b} {a|x}';

const bar = spec(
	'bar',
	[
		{ channel: 'x', field: 0, measure: 'nominal' },
		{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'sum' }
	],
	[HOSTILE, 'units'],
	[
		['a', null, true],
		[3, 4.5, null]
	]
);

/** Options are plain data; JSON round trips prove there are no functions. */
const json = (value: unknown) => JSON.parse(JSON.stringify(value)) as unknown;

group('toOption', () => {
	it('renders a table as HTML, not ECharts', () => {
		expect(toOption(spec('table', [], ['a'], [[1]]))).toBeNull();
	});

	it('maps a bar spec to a category axis and bars', () => {
		const option = toOption(bar);
		expect(option).toMatchObject({
			xAxis: { type: 'category', name: HOSTILE, data: ['a', MISSING_LABEL, 'true'] },
			yAxis: { type: 'value', name: 'units（合計）' },
			series: [{ type: 'bar', data: [3, 4.5, null] }],
			tooltip: { renderMode: 'richText' }
		});
	});

	it('maps a line spec to a time axis with gaps for missing values', () => {
		const option = toOption(
			spec(
				'line',
				[
					{ channel: 'x', field: 0, measure: 'temporal' },
					{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'mean' }
				],
				['date', 'price'],
				[
					['2024-01-03', '2024-01-04'],
					[1.5, null]
				]
			)
		);
		expect(option).toMatchObject({
			xAxis: { type: 'time', name: 'date' },
			yAxis: { name: 'price（平均）' },
			series: [
				{
					type: 'line',
					data: [
						['2024-01-03', 1.5],
						['2024-01-04', null]
					]
				}
			]
		});
	});

	it('names the time step of a grouped line on the axis and in the title', () => {
		const grouped = spec(
			'line',
			[
				{ channel: 'x', field: 0, measure: 'temporal', time_unit: 'month' },
				{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'sum' }
			],
			['date', 'units'],
			[
				['2024-01-01', '2024-02-01'],
				[10, 12]
			]
		);
		expect(toOption(grouped)).toMatchObject({
			xAxis: { type: 'time', name: 'date（月ごと）' },
			yAxis: { name: 'units（合計）' }
		});
		expect(describe(grouped)).toBe('折れ線グラフ: date（月ごと） × units（合計）');
	});

	it('maps a scatter spec to value pairs', () => {
		const option = toOption(
			spec(
				'scatter',
				[
					{ channel: 'x', field: 0, measure: 'quantitative' },
					{ channel: 'y', field: 1, measure: 'quantitative' }
				],
				['x', 'y'],
				[
					[1, 2],
					[3, 4]
				]
			)
		);
		expect(option).toMatchObject({
			xAxis: { type: 'value', name: 'x' },
			yAxis: { type: 'value', name: 'y' },
			series: [
				{
					type: 'scatter',
					data: [
						[1, 3],
						[2, 4]
					]
				}
			]
		});
	});

	it('draws a scatter plot with many points as one element', () => {
		const large = (points: number) => {
			const values = Array.from({ length: points }, (_, i) => i);
			const option = toOption(
				spec(
					'scatter',
					[
						{ channel: 'x', field: 0, measure: 'quantitative' },
						{ channel: 'y', field: 1, measure: 'quantitative' }
					],
					['x', 'y'],
					[values, values]
				)
			);
			return (option?.series as { large?: boolean }[])[0]?.large;
		};
		expect(large(1000)).toBe(false);
		expect(large(1001)).toBe(true);
	});

	it('maps a pie spec to named slices', () => {
		const option = toOption(
			spec(
				'pie',
				[
					{ channel: 'color', field: 0, measure: 'nominal' },
					{ channel: 'theta', field: 1, measure: 'quantitative', aggregate: 'count' }
				],
				['region', 'count'],
				[
					['North', null],
					[2, 1]
				]
			)
		);
		expect(option).toMatchObject({
			series: [
				{
					type: 'pie',
					name: '件数',
					data: [
						{ name: 'North', value: 2 },
						{ name: MISSING_LABEL, value: 1 }
					]
				}
			]
		});
	});

	it('maps a heatmap spec to category indexes and counts', () => {
		const option = toOption(
			spec(
				'heatmap',
				[
					{ channel: 'x', field: 0, measure: 'nominal' },
					{ channel: 'y', field: 1, measure: 'nominal' },
					{ channel: 'color', field: 2, measure: 'quantitative', aggregate: 'count' }
				],
				['region', 'product', 'count'],
				[
					['N', 'N', 'S'],
					['a', 'b', 'a'],
					[2, 1, 5]
				]
			)
		);
		expect(option).toMatchObject({
			xAxis: { type: 'category', data: ['N', 'S'] },
			yAxis: { type: 'category', data: ['a', 'b'] },
			visualMap: { min: 0, max: 5 },
			series: [
				{
					type: 'heatmap',
					data: [
						[0, 0, 2],
						[0, 1, 1],
						[1, 0, 5]
					]
				}
			]
		});
	});

	it('orders heatmap categories as the core does, not by first appearance', () => {
		const option = toOption(
			spec(
				'heatmap',
				[
					{ channel: 'x', field: 0, measure: 'nominal' },
					{ channel: 'y', field: 1, measure: 'nominal' },
					{ channel: 'color', field: 2, measure: 'quantitative', aggregate: 'count' }
				],
				['x', 'y', 'count'],
				[
					['a', 'b'],
					[10, 2],
					[1, 1]
				]
			)
		);
		expect(option).toMatchObject({
			yAxis: { data: ['2', '10'] },
			series: [
				{
					data: [
						[0, 1, 1],
						[1, 0, 1]
					]
				}
			]
		});
	});
});

const histogram = spec(
	'histogram',
	[
		{ channel: 'x', field: 0, measure: 'quantitative' },
		{ channel: 'x2', field: 1, measure: 'quantitative' },
		{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'count' }
	],
	[HOSTILE, HOSTILE, 'count'],
	[
		[0, 0.2, 0.4],
		[0.2, 0.4, 0.6],
		[3, 0, 5]
	]
);

group('histogram', () => {
	it('maps bins to touching bars labelled with their ranges', () => {
		expect(toOption(histogram)).toMatchObject({
			xAxis: { type: 'category', name: HOSTILE, data: ['0–0.2', '0.2–0.4', '0.4–0.6'] },
			yAxis: { type: 'value', name: '件数' },
			series: [{ type: 'bar', data: [3, 0, 5], barCategoryGap: '0%' }]
		});
	});

	it('titles a histogram with its column', () => {
		expect(describe(histogram)).toBe(`ヒストグラム: ${HOSTILE}（件数）`);
	});

	it('labels a bin with a missing edge as missing', () => {
		expect(binLabel(1, null)).toBe(`1–${MISSING_LABEL}`);
	});
});

const N = null;
const boxplot = spec(
	'boxplot',
	[
		{ channel: 'x', field: 0, measure: 'nominal' },
		{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'lower_whisker' },
		{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'q1' },
		{ channel: 'y', field: 3, measure: 'quantitative', aggregate: 'median' },
		{ channel: 'y', field: 4, measure: 'quantitative', aggregate: 'q3' },
		{ channel: 'y', field: 5, measure: 'quantitative', aggregate: 'upper_whisker' },
		{ channel: 'y', field: 6, measure: 'quantitative', aggregate: 'outlier' }
	],
	[HOSTILE, 'units', 'units', 'units', 'units', 'units', 'units'],
	[
		['a', 'a', 'a', HOSTILE],
		[1, N, N, 5],
		[2, N, N, 5.5],
		[3, N, N, 6],
		[4, N, N, 6.5],
		[4, N, N, 7],
		[N, 100, -9, N]
	]
);

group('boxplot', () => {
	it('maps statistic rows to boxes and outlier rows to points of their box', () => {
		expect(toOption(boxplot)).toMatchObject({
			xAxis: { type: 'category', name: HOSTILE, data: ['a', HOSTILE] },
			yAxis: { type: 'value', name: 'units' },
			series: [
				{
					type: 'boxplot',
					data: [
						[1, 2, 3, 4, 4],
						[5, 5.5, 6, 6.5, 7]
					]
				},
				{
					type: 'scatter',
					name: '外れ値',
					data: [
						[0, 100],
						[0, -9]
					]
				}
			]
		});
	});

	it('titles a box plot with its category and value columns', () => {
		expect(describe(boxplot)).toBe(`箱ひげ図: ${HOSTILE} × units`);
	});
});

const seriesBar = (stack: boolean) =>
	spec(
		'bar',
		[
			{ channel: 'x', field: 0, measure: 'nominal' },
			{ channel: 'color', field: 1, measure: 'nominal' },
			{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'sum', stack }
		],
		['region', HOSTILE, 'units'],
		[
			['a', 'a', 'b'],
			['x', 'y', 'y'],
			[1, 2, 3]
		]
	);

const seriesLine = spec(
	'line',
	[
		{ channel: 'x', field: 0, measure: 'temporal', time_unit: 'month' },
		{ channel: 'color', field: 1, measure: 'nominal' },
		{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'mean' }
	],
	['date', 'region', 'price'],
	[
		['2024-01-01', '2024-01-01', '2024-02-01'],
		['x', 'y', 'x'],
		[1.5, 2.5, null]
	]
);

group('series', () => {
	it('maps a stacked bar spec to one stacked bar series per color, aligned by category', () => {
		const option = toOption(seriesBar(true));
		expect(option).toMatchObject({
			legend: { type: 'scroll' },
			xAxis: { type: 'category', data: ['a', 'b'] },
			series: [
				{ type: 'bar', name: 'x', data: [1, null], stack: 'total' },
				{ type: 'bar', name: 'y', data: [2, 3], stack: 'total' }
			]
		});
	});

	it('draws bars side by side when the core does not stack them', () => {
		const option = toOption(seriesBar(false)) as { series: object[] };
		expect(option.series).toHaveLength(2);
		for (const series of option.series) expect(series).not.toHaveProperty('stack');
	});

	it('maps a line spec with series to one line per color', () => {
		expect(toOption(seriesLine)).toMatchObject({
			legend: { type: 'scroll' },
			xAxis: { type: 'time', name: 'date（月ごと）' },
			series: [
				{
					type: 'line',
					name: 'x',
					data: [
						['2024-01-01', 1.5],
						['2024-02-01', null]
					]
				},
				{ type: 'line', name: 'y', data: [['2024-01-01', 2.5]] }
			]
		});
	});

	it('names the series column in the title', () => {
		expect(describe(seriesBar(true))).toBe(`棒グラフ: region × units（合計）、${HOSTILE}ごと`);
		expect(describe(seriesLine)).toBe('折れ線グラフ: date（月ごと） × price（平均）、regionごと');
	});
});

const bubble = spec(
	'scatter',
	[
		{ channel: 'x', field: 0, measure: 'quantitative' },
		{ channel: 'y', field: 1, measure: 'quantitative' },
		{ channel: 'size', field: 2, measure: 'quantitative' }
	],
	['area', 'income', HOSTILE],
	[
		[1, 2, 3],
		[4, 5, 6],
		[0, 25, 100]
	]
);

group('bubble', () => {
	const [min, max] = BUBBLE_DIAMETERS;

	it('sizes points so that the area above the smallest grows with the value', () => {
		expect(toOption(bubble)).toMatchObject({
			xAxis: { type: 'value', name: 'area' },
			yAxis: { type: 'value', name: 'income' },
			series: [
				{
					type: 'scatter',
					name: HOSTILE,
					data: [
						{ value: [1, 4, 0], symbolSize: min },
						{ value: [2, 5, 25], symbolSize: min + (max - min) * 0.5 },
						{ value: [3, 6, 100], symbolSize: max }
					]
				}
			]
		});
	});

	it('gives zero, missing, negative or all-zero sizes the smallest bubble', () => {
		expect(bubbleDiameter(0, 10)).toBe(min);
		expect(bubbleDiameter(null, 10)).toBe(min);
		expect(bubbleDiameter(-5, 10)).toBe(min);
		expect(bubbleDiameter(0, 0)).toBe(min);
		expect(bubbleDiameter(20, 10)).toBe(max);
	});

	it('names the size column in the title', () => {
		expect(describe(bubble)).toBe(`散布図: area × income、大きさ: ${HOSTILE}`);
	});
});

const treemap = spec(
	'treemap',
	[
		{ channel: 'color', field: 0, measure: 'nominal' },
		{ channel: 'size', field: 1, measure: 'quantitative', aggregate: 'sum' }
	],
	[HOSTILE, 'units'],
	[
		['a', 'b', null],
		[3, null, 1]
	]
);

const nestedTreemap = spec(
	'treemap',
	[
		{ channel: 'color', field: 0, measure: 'nominal' },
		{ channel: 'detail', field: 1, measure: 'nominal' },
		{ channel: 'size', field: 2, measure: 'quantitative', aggregate: 'count' }
	],
	['region', HOSTILE, 'count'],
	[
		['N', 'N', 'S'],
		['A', 'B', 'A'],
		[5, 2, 3]
	]
);

group('treemap', () => {
	it('maps categories to rectangles sized by their amounts', () => {
		expect(treemapNodes(treemap)).toEqual([
			{ name: 'a', value: 3 },
			{ name: 'b', value: 0 },
			{ name: MISSING_LABEL, value: 1 }
		]);
		expect(toOption(treemap)).toMatchObject({
			series: [{ type: 'treemap', name: 'units（合計）', roam: false, nodeClick: false }]
		});
	});

	it('nests the details of each category under it, with the category total', () => {
		expect(treemapNodes(nestedTreemap)).toEqual([
			{
				name: 'N',
				value: 7,
				children: [
					{ name: 'A', value: 5 },
					{ name: 'B', value: 2 }
				]
			},
			{ name: 'S', value: 3, children: [{ name: 'A', value: 3 }] }
		]);
		const option = toOption(nestedTreemap) as { series: { levels: object[] }[] };
		expect(option.series[0]?.levels[1]).toMatchObject({ upperLabel: { show: true } });
	});

	it('titles a treemap with its levels and amount', () => {
		expect(describe(treemap)).toBe(`ツリーマップ: ${HOSTILE} × units（合計）`);
		expect(describe(nestedTreemap)).toBe(`ツリーマップ: region > ${HOSTILE} × 件数`);
	});
});

const ALL_KINDS: ChartSpec[] = [
	bar,
	spec(
		'line',
		[
			{ channel: 'x', field: 0, measure: 'temporal' },
			{ channel: 'y', field: 1, measure: 'quantitative' }
		],
		[HOSTILE, HOSTILE],
		[['2024-01-01'], [HOSTILE]]
	),
	spec(
		'scatter',
		[
			{ channel: 'x', field: 0, measure: 'quantitative' },
			{ channel: 'y', field: 1, measure: 'quantitative' }
		],
		[HOSTILE, HOSTILE],
		[[1], [2]]
	),
	spec(
		'pie',
		[
			{ channel: 'color', field: 0, measure: 'nominal' },
			{ channel: 'theta', field: 1, measure: 'quantitative' }
		],
		[HOSTILE, HOSTILE],
		[[HOSTILE], [1]]
	),
	spec(
		'heatmap',
		[
			{ channel: 'x', field: 0, measure: 'nominal' },
			{ channel: 'y', field: 1, measure: 'nominal' },
			{ channel: 'color', field: 2, measure: 'quantitative' }
		],
		[HOSTILE, HOSTILE, HOSTILE],
		[[HOSTILE], [HOSTILE], [1]]
	),
	histogram,
	boxplot,
	treemap,
	nestedTreemap,
	seriesBar(true),
	seriesLine,
	bubble
];

group('options never build markup', () => {
	it.each(ALL_KINDS.map((s) => [s.kind, s] as const))(
		'%s uses rich-text tooltips and no formatter',
		(_, s) => {
			const option = toOption(s);
			expect(option?.tooltip).toMatchObject({ renderMode: 'richText' });
			// Plain data: a JSON round trip keeps everything, so there are no functions.
			expect(json(option)).toEqual(option);
			expect(JSON.stringify(option)).not.toContain('formatter');
		}
	);
});

group('compareValues', () => {
	it('orders like the core: booleans, numbers, text by code point, missing last', () => {
		const values = ['b', null, 10, true, 'a', 2, false, '😀', 'ｚ'];
		expect([...values].sort(compareValues)).toEqual([
			false,
			true,
			2,
			10,
			'a',
			'b',
			'ｚ',
			'😀',
			null
		]);
	});
});

group('describe', () => {
	it('titles a chart with its fields and aggregate as plain text', () => {
		expect(describe(bar)).toBe(`棒グラフ: ${HOSTILE} × units（合計）`);
		expect(describe(spec('table', [], ['a', 'b'], [[], []]))).toBe('テーブル（2 列）');
	});
});

group('label', () => {
	it('turns cells into labels', () => {
		expect([null, 1.5, false, 'x'].map(label)).toEqual([MISSING_LABEL, '1.5', 'false', 'x']);
	});
});
