import { describe, expect, it } from 'vitest';
import type { Omitted, Rejected, Schema } from '../spec';
import { bindingText, groupByKind, omittedText, reasonText, summaryText } from './reasons';

const schema: Schema = {
	row_count: 10,
	columns: [
		{ name: 'id', data_type: 'string', measure: 'nominal', cardinality: 10, missing_ratio: 0 },
		{ name: 'n', data_type: 'integer', measure: 'quantitative', cardinality: 9, missing_ratio: 0.6 }
	]
};

const rejected = (
	reason: Rejected['reason'],
	channels: Rejected['binding']['channels'] = { x: 0 }
): Rejected => ({
	kind: 'bar',
	binding: { channels },
	reason
});

describe('reasonText', () => {
	it('explains edits that do not fit', () => {
		expect(reasonText({ reason: 'same_column', column: 1 }, schema)).toBe(
			'「n」が 2 か所に使われています'
		);
		expect(reasonText({ reason: 'unsupported_aggregate', aggregate: 'max' }, schema)).toBe(
			'このグラフでは使えない集計方法です'
		);
	});

	it('explains each reason with the column name and numbers', () => {
		expect(
			reasonText({ reason: 'too_many_categories', column: 0, limit: 50, actual: 1200 }, schema)
		).toBe('「id」の値の種類が多すぎます（1,200 種類、上限 50）');
		expect(
			reasonText({ reason: 'too_many_missing', column: 1, limit: 0.5, actual: 0.6 }, schema)
		).toBe('「n」の欠損が多すぎます（60%、上限 50%）');
		expect(reasonText({ reason: 'not_enough_rows', min: 2, actual: 1 }, schema)).toBe(
			'行が足りません（1 行、2 行以上が必要）'
		);
	});

	it('explains why a quantity is not split into parts of a whole', () => {
		expect(reasonText({ reason: 'not_additive', column: 1 }, schema)).toBe(
			'「n」は合計しても意味のない量（単価・率など）なので、全体に占める割合では表しません'
		);
	});

	it('shows column names as they are, without interpreting them', () => {
		const hostile: Schema = {
			row_count: 1,
			columns: [{ ...schema.columns[0], name: '<b>x</b> {a|y}' }]
		};
		expect(reasonText({ reason: 'not_numeric', column: 0 }, hostile)).toBe(
			'「<b>x</b> {a|y}」が数値ではありません'
		);
	});

	it('falls back for unknown reasons', () => {
		expect(reasonText({ reason: 'something_new' }, schema)).toBe('表示できませんでした');
	});
});

describe('bindingText', () => {
	it('lists the column names of the candidate with their roles', () => {
		expect(bindingText(rejected({ reason: 'x' }, { x: 0, y: 1 }), schema)).toBe(
			'横軸: id、縦軸: n'
		);
		expect(bindingText(rejected({ reason: 'x' }, { color: 0, detail: 1 }), schema)).toBe(
			'色: id、内訳: n'
		);
		expect(bindingText(rejected({ reason: 'x' }, {}), schema)).toBe('データ全体');
	});
});

describe('groupByKind', () => {
	const pie: Rejected = {
		kind: 'pie',
		binding: { channels: { color: 0 } },
		reason: { reason: 'x' }
	};
	const bar = rejected({ reason: 'y' });
	const omitted: Omitted[] = [
		{ kind: 'scatter', count: 730, at_least: false },
		{ kind: 'bar', count: 10, at_least: false }
	];

	it('groups by kind in a fixed order, with the omitted count of each kind', () => {
		const groups = groupByKind([pie, bar, bar], omitted);
		expect(groups.map((g) => [g.kind, g.rejected.length, g.omitted?.count ?? 0])).toEqual([
			['bar', 2, 10],
			['scatter', 0, 730],
			['pie', 1, 0]
		]);
	});

	it('leaves out kinds with nothing to show', () => {
		expect(groupByKind([], [])).toEqual([]);
		expect(groupByKind([], [{ kind: 'line', count: 0, at_least: false }])).toEqual([]);
	});
});

describe('summaryText and omittedText', () => {
	it('counts the rejected candidates and the ones never tried', () => {
		expect(summaryText([rejected({ reason: 'x' })], [])).toBe('表示できなかった候補（1 件）');
		expect(
			summaryText(
				[],
				[
					{ kind: 'scatter', count: 10_730, at_least: true },
					{ kind: 'bar', count: 10, at_least: false }
				]
			)
		).toBe('表示できなかった候補（0 件、試していない候補 10,740 件以上）');
	});

	it('says "at least" when counting stopped', () => {
		expect(omittedText({ kind: 'bar', count: 10, at_least: false })).toBe(
			'候補が多いため、ほかの 10 件は試していません'
		);
		expect(omittedText({ kind: 'scatter', count: 10_000, at_least: true })).toBe(
			'候補が多いため、ほかの 10,000 件以上は試していません'
		);
	});
});
