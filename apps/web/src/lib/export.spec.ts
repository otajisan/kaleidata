import { describe, expect, it } from 'vitest';
import { dataUrlToBlob, imageFileName, sanitizeFileName } from './export';
import { SPEC_VERSION, type ChartSpec } from './spec';

describe('sanitizeFileName', () => {
	it.each([
		['product', 'product'],
		['a/b\\c:d*e?f"g<h>i|j', 'a_b_c_d_e_f_g_h_i_j'],
		['tab\tand\nnewline', 'tab and newline'],
		['bidi‮gnp.exe', 'bidi_gnp.exe'],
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

	it('shortens long names by characters, not bytes', () => {
		const name = sanitizeFileName('あ'.repeat(300));
		expect([...name]).toHaveLength(100);
	});
});

describe('imageFileName', () => {
	it('joins the kind and the field names', () => {
		const spec: ChartSpec = {
			spec_version: SPEC_VERSION,
			kind: 'bar',
			encodings: [],
			data: { fields: ['product', 'units/day'], columns: [[], []] }
		};
		expect(imageFileName(spec)).toBe('bar_product_units_day.png');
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
