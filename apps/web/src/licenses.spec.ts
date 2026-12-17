import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { isAllowed, licenseSections, licenseText } from '../licenses';

describe('isAllowed', () => {
	it('accepts an expression that allowed licenses can meet', () => {
		for (const license of [
			'MIT',
			'MIT/Apache-2.0',
			'GPL-3.0-only OR MIT',
			'(MIT OR Apache-2.0) AND Unicode-3.0'
		]) {
			expect(isAllowed(license), license).toBe(true);
		}
	});

	it('refuses the others', () => {
		for (const license of [
			'',
			'GPL-3.0-only',
			'MIT AND GPL-3.0-only',
			'(GPL-3.0-only OR MIT) AND GPL-3.0-only',
			'SEE LICENSE IN x'
		]) {
			expect(isAllowed(license), license).toBe(false);
		}
	});
});

describe('with a package', () => {
	let dir: string;
	beforeEach(() => {
		dir = mkdtempSync(path.join(tmpdir(), 'kaleidata-'));
	});
	afterEach(() => rmSync(dir, { recursive: true }));
	const write = (file: string, text: string) => writeFileSync(path.join(dir, file), text);
	const pkg = (name: string, license: string | null) => ({ name, version: '1.0.0', license, dir });

	it('takes only the MIT text when there is a choice, and all texts when not', () => {
		write('LICENSE-MIT', 'mit\r\n');
		write('LICENSE-APACHE', 'apache');
		write('NOTICE', 'notice');
		expect(licenseText(pkg('a', 'MIT OR Apache-2.0'))).toBe('mit\n\nnotice');
		expect(licenseText(pkg('a', 'MIT AND Apache-2.0'))).toBe('apache\n\nmit\n\nnotice');
	});

	it('fails without a license or its text', () => {
		expect(() => licenseText(pkg('a', 'MIT'))).toThrow('a has no license text');
		write('LICENSE', 'text');
		expect(() => licenseText(pkg('a', null))).toThrow('not allowed');
		expect(() => licenseText(pkg('a', 'GPL-3.0-only'))).toThrow('not allowed');
	});

	it('lists packages with the same text together', () => {
		write('LICENSE', 'text');
		expect(licenseSections([pkg('b', 'MIT'), pkg('a', 'MIT')])).toBe(
			'a 1.0.0 (MIT)\nb 1.0.0 (MIT)\n\ntext'
		);
	});
});
