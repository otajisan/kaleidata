import { describe, expect, it } from 'vitest';
import { LOAD_ERROR_MESSAGES, MAX_FILE_BYTES, refuseFile } from './file-input';

describe('refuseFile', () => {
	it.each([
		'data.csv',
		'DATA.CSV',
		'a.tsv',
		'a.tab',
		'a.txt',
		'a.json',
		'a.b.json',
		'a.ndjson',
		'a.JSONL'
	])('accepts %s', (name) => {
		expect(refuseFile({ name, size: 10 })).toBeNull();
	});

	it.each(['a.xlsx', 'a.csv.zip', 'csv', 'a', 'a.jsonl.gz'])(
		'refuses %s as unsupported',
		(name) => {
			expect(refuseFile({ name, size: 10 })).toBe('unsupported_type');
		}
	);

	it('accepts a file exactly at the size limit and refuses one byte more', () => {
		expect(refuseFile({ name: 'a.csv', size: MAX_FILE_BYTES })).toBeNull();
		expect(refuseFile({ name: 'a.csv', size: MAX_FILE_BYTES + 1 })).toBe('too_large');
	});

	it('leaves empty files to the core', () => {
		expect(refuseFile({ name: 'a.csv', size: 0 })).toBeNull();
	});
});

describe('LOAD_ERROR_MESSAGES', () => {
	it('has fixed text for every kind', () => {
		for (const message of Object.values(LOAD_ERROR_MESSAGES)) {
			expect(message).toMatch(/。$/);
		}
	});
});
