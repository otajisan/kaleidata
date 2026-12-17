import { describe, expect, it } from 'vitest';
import { SPEC_VERSION, type Binding, type ChartSpec, type Schema } from '../spec';
import { toOption, type ChartOption } from './adapter';
import {
	aggregateChoices,
	applyLook,
	bindColumn,
	chooseAggregate,
	COLUMN_FIELDS,
	columnChoices,
	DEFAULT_LOOK,
	withFirstColor
} from './edit';
import { renderSvg } from './render';
import { THEMES } from './themes';

const bars: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'bar',
	encodings: [
		{ channel: 'x', field: 0, measure: 'nominal' },
		{ channel: 'color', field: 1, measure: 'nominal' },
		{ channel: 'y', field: 2, measure: 'quantitative', aggregate: 'sum' }
	],
	data: {
		fields: ['k', 'series', 'n'],
		columns: [
			['a', 'a'],
			['s', 't'],
			[1, 2]
		]
	}
};

const pie: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'pie',
	encodings: [
		{ channel: 'color', field: 0, measure: 'nominal' },
		{ channel: 'theta', field: 1, measure: 'quantitative', aggregate: 'sum' }
	],
	data: {
		fields: ['k', 'n'],
		columns: [
			['a', 'b'],
			[1, 2]
		]
	}
};

function option(spec: ChartSpec): ChartOption {
	const built = toOption(spec);
	if (!built) throw new Error('no option');
	return built;
}

describe('applyLook', () => {
	it('changes nothing by default and never the option it is given', () => {
		const original = option(bars);
		const before = JSON.stringify(original);
		expect(applyLook(original, DEFAULT_LOOK, true)).toEqual(original);
		applyLook(original, { title: 't', xName: 'x', yName: 'y', legend: false, color: 1 }, true);
		expect(JSON.stringify(original)).toBe(before);
	});

	it('names the axes and hides the legend', () => {
		const out = applyLook(option(bars), { ...DEFAULT_LOOK, xName: 'X', yName: 'Y', legend: false });
		expect(out).toMatchObject({ xAxis: { name: 'X' }, yAxis: { name: 'Y' }, grid: { top: 32 } });
		expect(out.legend).toBeUndefined();
	});

	it('draws the title only in files, and moves the chart below it', async () => {
		const look = { ...DEFAULT_LOOK, title: '<b>{a|売上}</b>' };
		expect(applyLook(option(bars), look).title).toBeUndefined();
		for (const spec of [bars, pie]) {
			const svg = await renderSvg(spec, THEMES.light, look);
			expect(svg).toContain('&lt;b&gt;{a|売上}&lt;/b&gt;');
			expect(svg).not.toContain('<b>');
		}
		expect(applyLook(option(bars), look, true)).toMatchObject({
			grid: { top: 92 },
			legend: { top: 36 }
		});
		expect(applyLook(option(pie), look, true)).toMatchObject({ series: [{ top: 36 }] });
		const plain = applyLook(option(bars), { ...look, legend: false }, true);
		expect(plain).toMatchObject({ grid: { top: 68 } });
		const blank = { ...DEFAULT_LOOK, title: '  ' };
		expect(applyLook(option(bars), blank, true).title).toBeUndefined();
	});
});

describe('withFirstColor', () => {
	it('rotates the palette and keeps the unchanged theme itself', () => {
		const theme = THEMES['color-safe'];
		expect(withFirstColor(theme, 0)).toBe(theme);
		// The choice may come from a longer palette.
		expect(withFirstColor(theme, 6)).toBe(theme);
		const rotated = withFirstColor(theme, 2);
		expect(rotated.palette[0]).toBe(theme.palette[2]);
		expect([...rotated.palette].sort()).toEqual([...theme.palette].sort());
	});
});

describe('editing the data', () => {
	const schema: Schema = {
		row_count: 2,
		columns: [
			{ name: 'k', data_type: 'string', measure: 'nominal', cardinality: 2, missing_ratio: 0 },
			{ name: 'n', data_type: 'integer', measure: 'quantitative', cardinality: 2, missing_ratio: 0 }
		]
	};
	const binding: Binding = { channels: { x: 0, y: 1 }, aggregate: 'max' };

	it('offers the columns that fit a channel', () => {
		const names = COLUMN_FIELDS.bar.map((field) =>
			columnChoices(field, schema).map((c) => [c.index, c.name])
		);
		expect(names).toEqual([[[0, 'k']], [[1, 'n']], [[0, 'k']]]);
	});

	it('drops a chosen aggregate with the column it was for', () => {
		expect(bindColumn('bar', binding, 'x', 3)).toEqual({
			channels: { x: 3, y: 1 },
			aggregate: 'max'
		});
		expect(bindColumn('bar', binding, 'y', 2)).toEqual({ channels: { x: 0, y: 2 } });
		expect(bindColumn('bar', binding, 'y', undefined)).toEqual({ channels: { x: 0 } });
	});

	it('offers aggregates only for a value column, and only sums for parts of a whole', () => {
		expect(aggregateChoices('bar', binding)).toEqual(['sum', 'mean', 'min', 'max']);
		expect(aggregateChoices('bar', { channels: { x: 0 } })).toEqual([]);
		expect(aggregateChoices('pie', { channels: { color: 0, theta: 1 } })).toEqual(['sum']);
		expect(aggregateChoices('scatter', { channels: { x: 0, y: 1 } })).toEqual([]);
		expect(chooseAggregate(binding, undefined)).toEqual({ channels: { x: 0, y: 1 } });
	});
});
