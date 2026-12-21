import { describe, expect, it } from 'vitest';
import { DEFAULT_LOOK } from '../lib/charts/edit';
import { THEMES } from '../lib/charts/themes';
import { SPEC_VERSION, type ChartSpec } from '../lib/spec';
import { PAYLOAD_ID, type Payload } from './payload';
import {
	fillTemplate,
	PAYLOAD_MARK,
	TITLE_MARK,
	viewerTemplate,
	type ViewerParts
} from './template';

const parts: ViewerParts = {
	script: 'show()',
	scriptHash: "'sha256-script'",
	css: 'main{}',
	cssHash: "'sha256-css'",
	licenses: 'A <b> & B'
};

const spec: ChartSpec = {
	spec_version: SPEC_VERSION,
	kind: 'table',
	encodings: [],
	data: { fields: ["$& $' $` $$"], columns: [[PAYLOAD_MARK]] }
};
const payload: Payload = { theme: THEMES.light, charts: [{ spec, look: DEFAULT_LOOK }] };

describe('viewerTemplate', () => {
	it('has each mark once, and escapes the licenses', () => {
		const template = viewerTemplate(parts);
		expect(template.split(TITLE_MARK)).toHaveLength(2);
		expect(template.split(PAYLOAD_MARK)).toHaveLength(2);
		expect(template).toContain('<pre>A &lt;b&gt; &amp; B</pre>');
	});

	it('refuses parts that would hold a mark', () => {
		expect(() => viewerTemplate({ ...parts, css: TITLE_MARK })).toThrow();
		expect(() => viewerTemplate({ ...parts, script: PAYLOAD_MARK })).toThrow();
	});
});

describe('fillTemplate', () => {
	const html = fillTemplate(viewerTemplate(parts), payload, `$& ${TITLE_MARK} <x>`);

	it('takes values as they are, never as replacement patterns or marks', () => {
		expect(html).not.toContain('<!--');
		expect(html).toContain(`<title>$&amp; &lt;!--kaleidata:title--&gt; &lt;x&gt;</title>`);
		const json = new RegExp(`id="${PAYLOAD_ID}">(.*?)</script>`, 's').exec(html)?.[1];
		expect(JSON.parse(json ?? '')).toEqual(payload);
	});
});
