import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { decodeText } from './decode';

const fixture = (name: string) =>
	new Uint8Array(
		readFileSync(new URL(`../../../../../fixtures/encoding/${name}`, import.meta.url))
	);

describe('decodeText', () => {
	it('decodes Shift_JIS including Windows extensions and half-width katakana', () => {
		const lines = decodeText(fixture('shift_jis.csv'), 'shift_jis').split('\r\n');
		expect(lines[0]).toBe('地域,商品,数量,備考');
		expect(lines[1]).toBe('関東,りんご,12,ｶﾅ半角');
		expect(lines[2]).toBe('関西,みかん,7,表示（ソ）');
		expect(lines[3]).toBe('九州,ぶどう,30,①②');
	});

	it('removes the UTF-8 byte order mark', () => {
		expect(decodeText(fixture('utf8_bom.csv'), 'utf-8')).toBe('地域,数量\n関東,12\n');
	});

	it('decodes UTF-16LE and removes its byte order mark', () => {
		expect(decodeText(fixture('utf16le.tsv'), 'utf-16le')).toBe(
			'地域\t数量\r\n関東\t12\r\n関西\t7\r\n'
		);
	});

	it('replaces invalid bytes instead of throwing', () => {
		expect(decodeText(new Uint8Array([0x61, 0xff, 0x62]), 'utf-8')).toBe('a�b');
	});
});
