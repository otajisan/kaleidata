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

	const example = (language: string) =>
		guide.split(`\`\`\`${language}\n`)[1]?.split('```')[0] ?? '';
	const PATHS = ['/', '/_app/immutable/x.js', '/_app/immutable/workers/x.js'];

	it.each(PATHS)('sets the same headers with nginx for %s', (pathname) => {
		const config = example('nginx');
		const read = (block: string) =>
			new Map([...block.matchAll(/add_header (\S+) "(.*)" always;/g)].map((m) => [m[1], m[2]]));
		const locations = [...config.matchAll(/location (\/\S*) \{(.*?)\n {4}\}/gs)];
		// The longest prefix wins, and nothing outside its block applies.
		const [best] = locations
			.filter(([, prefix]) => prefix && pathname.startsWith(prefix))
			.sort((a, b) => (b[1] ?? '').length - (a[1] ?? '').length);
		const block = best?.[2] ?? config.slice(0, config.indexOf('location /'));
		expect(read(block)).toEqual(headersFor(pathname));
	});

	it('sets the same headers with Caddy', () => {
		// Each header is set once for a path, so the order does not matter.
		expect(example('caddyfile').match(/^\t(@|header).*$/gm)).toEqual([
			'\theader Referrer-Policy "no-referrer"',
			'\theader X-Content-Type-Options "nosniff"',
			'\theader /_app/immutable/* Cache-Control "public, max-age=31536000, immutable"',
			'\t@worker path /_app/immutable/workers/*',
			`\theader @worker Content-Security-Policy "${WORKER_CSP}"`,
			'\t@page not path /_app/immutable/workers/*',
			`\theader @page Content-Security-Policy "${PAGE_CSP}"`
		]);
	});

	it('names the current version', () => {
		const { version } = JSON.parse(
			readFileSync(path.join(import.meta.dirname, '../package.json'), 'utf8')
		) as { version: string };
		const versions = [...guide.matchAll(/ghcr\.io\/otajisan\/kaleidata:([\w.-]+)/g)];
		expect(versions.length).toBeGreaterThan(0);
		for (const [, named] of versions) expect(named).toBe(version);
	});
});
