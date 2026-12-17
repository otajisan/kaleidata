import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { PAYLOAD_ID } from '../viewer/payload';
import { DEFAULT_LOOK } from './charts/edit';
import { THEMES } from './charts/themes';
import { chartsHtml } from './html';
import { SPEC_VERSION, type ChartSpec } from './spec';

const HOSTILE = '</script><script>alert(1)</script><!-- \uD800';

const spec: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'table',
	encodings: [],
	data: { fields: [HOSTILE], columns: [[HOSTILE]] }
};
const payload = { theme: THEMES.light, charts: [{ spec, look: DEFAULT_LOOK }] };
const html = chartsHtml(payload, `${HOSTILE} & more`);

const hash = (text = '') => `'sha256-${createHash('sha256').update(text).digest('base64')}'`;

describe('chartsHtml', () => {
	it('holds the payload as text that no value can break out of', () => {
		// The payload, the viewer and nothing else.
		expect(html.match(/<script/g)).toHaveLength(2);
		expect(html.match(/<\/script/g)).toHaveLength(2);
		expect(html).not.toContain('<!--');
		const json = new RegExp(`id="${PAYLOAD_ID}">(.*?)</script>`, 's').exec(html)?.[1];
		expect(JSON.parse(json ?? '')).toEqual(payload);
		expect(html).toContain(
			'<title>&lt;/script&gt;&lt;script&gt;alert(1)&lt;/script&gt;&lt;!-- \uD800 &amp; more</title>'
		);
	});

	it('allows only its own script and styles, and no connections', () => {
		// The parser would turn these into line feeds, and the hashes would not match.
		expect(html).not.toContain('\r');
		const script = /<script>(.*?)<\/script>/s.exec(html)?.[1];
		const style = /<style>(.*?)<\/style>/s.exec(html)?.[1];
		const csp = /http-equiv="Content-Security-Policy" content="([^"]*)"/.exec(html)?.[1];
		expect(csp?.split('; ')).toEqual([
			"default-src 'none'",
			`script-src ${hash(script)}`,
			`style-src ${hash(style)}`,
			"base-uri 'none'",
			"form-action 'none'"
		]);
	});

	it('refers to nothing outside the file and carries the licenses', () => {
		// Minified code may look like tags; a browser reads none in a script.
		const markup = html.replace(/<script.*?<\/script>/gs, '');
		expect(markup).not.toMatch(/<(link|img|iframe|object|embed|base|a)\b|\ssrc=/i);
		for (const text of ['Apache License', 'Baidu', 'Microsoft', 'Bostock', 'kaleidata (MIT']) {
			expect(html).toContain(text);
		}
	});
});
