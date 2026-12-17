import { describe, expect, it } from 'vitest';
import { chartFileName, dataUrlToBlob, sanitizeFileName, specJson } from './export';
import { isValidSpec, SPEC_VERSION, type ChartSpec } from './spec';

describe('sanitizeFileName', () => {
	it.each([
		['product', 'product'],
		['a/b\\c:d*e?f"g<h>i|j', 'a_b_c_d_e_f_g_h_i_j'],
		['tab\tand\nnewline', 'tab and newline'],
		['bidi\u202Egnp.exe', 'bidi_gnp.exe'],
		['zero\u200Bwidth\uFEFF\u061C\u00ADmarks', 'zero_width_marks'],
		['..hidden..', 'hidden'],
		['  spaced  ', 'spaced'],
		['日本語の列名', '日本語の列名'],
		['con', 'con_'],
		['LPT1', 'LPT1_']
	])('%j becomes %j', (input, expected) => {
		expect(sanitizeFileName(input)).toBe(expected);
	});

	it('falls back when nothing is left', () => {
		expect(sanitizeFileName('///')).toBe('chart');
		expect(sanitizeFileName('')).toBe('chart');
	});

	it('shortens long names to 100 characters and 200 UTF-8 bytes', () => {
		expect([...sanitizeFileName('a'.repeat(300))]).toHaveLength(100);
		const japanese = sanitizeFileName('あ'.repeat(300));
		expect(new TextEncoder().encode(japanese).length).toBeLessThanOrEqual(200);
		expect([...japanese]).toHaveLength(66);
		expect([...sanitizeFileName('😀'.repeat(100))]).toHaveLength(50);
	});

	it('replaces lone surrogates', () => {
		expect(sanitizeFileName('a\uD800b')).toBe('a_b');
	});
});

const spec: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'bar',
	encodings: [
		{ channel: 'x', field: 0, measure: 'nominal' },
		{ channel: 'y', field: 1, measure: 'quantitative', aggregate: 'sum' }
	],
	data: {
		fields: ['product', 'units/day'],
		columns: [
			['a', null],
			[1.5, 2]
		]
	}
};

describe('chartFileName', () => {
	it('joins the kind and the field names', () => {
		expect(chartFileName(spec, 'png')).toBe('bar_product_units_day.png');
	});
});

describe('specJson', () => {
	it('round-trips to a valid spec', () => {
		const parsed: unknown = JSON.parse(specJson(spec));
		expect(parsed).toEqual(spec);
		expect(isValidSpec(parsed)).toBe(true);
	});
});

describe('dataUrlToBlob', () => {
	it('decodes base64 data URLs', async () => {
		const blob = dataUrlToBlob('data:image/png;base64,iVBORw0KGgo=');
		expect(blob.type).toBe('image/png');
		expect([...new Uint8Array(await blob.arrayBuffer())]).toEqual([
			0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a
		]);
	});

	it('rejects anything else', () => {
		expect(() => dataUrlToBlob('https://example.com/a.png')).toThrow();
		expect(() => dataUrlToBlob('data:image/svg+xml,<svg/>')).toThrow();
	});
});
