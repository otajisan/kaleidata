import { describe, expect, it } from 'vitest';
import type { Rejected, Schema } from '../spec';
import { bindingText, reasonText } from './reasons';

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
	it('explains each reason with the column name and numbers', () => {
		expect(
			reasonText(
				rejected({ reason: 'too_many_categories', column: 0, limit: 50, actual: 1200 }),
				schema
			)
		).toBe('「id」の値の種類が多すぎます（1,200 種類、上限 50）');
		expect(
			reasonText(
				rejected({ reason: 'too_many_missing', column: 1, limit: 0.5, actual: 0.6 }),
				schema
			)
		).toBe('「n」の欠損が多すぎます（60%、上限 50%）');
		expect(reasonText(rejected({ reason: 'not_enough_rows', min: 2, actual: 1 }), schema)).toBe(
			'行が足りません（1 行、2 行以上が必要）'
		);
	});

	it('explains why a quantity is not split into a pie', () => {
		expect(reasonText(rejected({ reason: 'not_additive', column: 1 }), schema)).toBe(
			'「n」は合計しても意味のない量（単価・率など）なので、円グラフにしません'
		);
	});

	it('falls back for unknown reasons', () => {
		expect(reasonText(rejected({ reason: 'something_new' }), schema)).toBe('表示できませんでした');
	});
});

describe('bindingText', () => {
	it('lists the column names of the candidate', () => {
		expect(bindingText(rejected({ reason: 'x' }, { x: 0, y: 1 }), schema)).toBe('id × n');
		expect(bindingText(rejected({ reason: 'x' }, {}), schema)).toBe('全体');
	});
});
