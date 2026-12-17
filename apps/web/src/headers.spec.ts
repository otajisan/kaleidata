import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { HEADER_RULES, PAGE_CSP, WORKER_CSP, headersFile, headersFor } from '../headers';

describe('headersFor', () => {
	it('gives worker scripts their own CSP, not joined with the CSP of pages', () => {
		const headers = headersFor('/_app/immutable/workers/core.worker-abc.js');
		expect(headers.get('Content-Security-Policy')).toBe(WORKER_CSP);
		expect(headers.get('Cache-Control')).toContain('immutable');
		expect(headers.get('X-Content-Type-Options')).toBe('nosniff');
	});

	it('gives pages a CSP that forbids framing, and no long caching', () => {
		const headers = headersFor('/');
		expect(headers.get('Content-Security-Policy')).toBe(PAGE_CSP);
		expect(PAGE_CSP).toContain("frame-ancestors 'none'");
		expect(headers.has('Cache-Control')).toBe(false);
	});

	it('joins the values of two rules, as Cloudflare does', () => {
		const headers = headersFor('/a/b', [
			{ path: '/*', set: { X: '1' } },
			{ path: '/a/b', set: { X: '2' } }
		]);
		expect(headers.get('X')).toBe('1, 2');
	});
});

describe('headersFile', () => {
	it('writes rules, dropped headers and values', () => {
		expect(headersFile([{ path: '/a/*', unset: ['X'], set: { X: '1', Y: '2' } }])).toBe(
			'/a/*\n  ! X\n  X: 1\n  Y: 2\n'
		);
	});

	it('stays within the limits and the order of Cloudflare', () => {
		const paths = HEADER_RULES.map((rule) => rule.path);
		expect(paths).toEqual([...paths].sort());
		for (const line of headersFile().split('\n')) expect(line.length).toBeLessThan(2000);
	});
});

describe('the self-hosting guide', () => {
	const guide = readFileSync(
		path.join(import.meta.dirname, '../../../docs/self-hosting.md'),
		'utf8'
	);

	it.each(['nginx', 'caddyfile'])('sets every header in the %s example', (language) => {
		const example = guide.split(`\`\`\`${language}\n`)[1]?.split('```')[0] ?? '';
		for (const { path: rulePath, set } of HEADER_RULES) {
			if (rulePath !== '/*') expect(example).toContain(rulePath.replace('*', ''));
			for (const [name, value] of Object.entries(set)) {
				expect(example).toContain(`${name} "${value}"`);
			}
		}
	});
});
